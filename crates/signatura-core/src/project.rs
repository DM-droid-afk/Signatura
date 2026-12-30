//! Persistencia local-first de un libro.
//!
//! Un proyecto es una carpeta portable:
//!
//! ```text
//! Mi Libro/
//! ├── signatura.toml      metadatos, diseño y tipografía
//! ├── outline.json        árbol de partes, capítulos, escenas y preliminares
//! ├── chapters/{id}.json  documentos ProseMirror
//! ├── assets/             imágenes del libro
//! ├── refs/               referencias bibliográficas opcionales (.bib)
//! ├── research/           fichas de investigación (personajes, lugares…)
//! └── .history/           copias de seguridad locales versionadas
//! ```
//!
//! Todas las escrituras son atómicas (archivo temporal + `rename`) para que un
//! cierre inesperado nunca deje un capítulo o el `signatura.toml` a medias.

use crate::error::{CoreError, IoContext, Result};
use crate::model::*;
use crate::references::{
    library_to_bibtex, parse_bibtex, Reference, ReferenceLibrary,
};
use crate::research::{ResearchCard, ResearchKind, StoredCard};
use crate::templates;
use base64::Engine;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tempfile::NamedTempFile;

const HISTORY_DIR: &str = ".history";
const MAX_SNAPSHOTS_PER_FILE: usize = 30;
const SNAPSHOT_INTERVAL: Duration = Duration::from_secs(120);

/// Límite de peso por imagen importada (25 MB).
const ASSET_MAX_BYTES: u64 = 25 * 1024 * 1024;
/// Formatos de imagen que Typst puede componer y que aceptamos importar.
const ASSET_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// Sufijo corto aleatorio (6 hex) para nombres de archivo únicos.
fn short_id() -> String {
    use uuid::Uuid;
    Uuid::new_v4().simple().to_string()[..6].to_string()
}

/// Proyecto abierto en memoria.
#[derive(Debug, Clone)]
pub struct Project {
    pub root: PathBuf,
    pub meta: ProjectFile,
    pub outline: Outline,
    pub documents: HashMap<String, ProseDoc>,
    /// Fichas de investigación cargadas desde `research/`.
    pub research: Vec<ResearchCard>,
    /// Fuentes bibliográficas cargadas desde `refs/references.json`.
    pub references: Vec<Reference>,
}

impl Project {
    // ------------------------------------------------------------------
    // Crear / abrir
    // ------------------------------------------------------------------

    /// Crea un libro nuevo a partir de una plantilla.
    pub fn create(
        parent_dir: impl AsRef<Path>,
        title: &str,
        author: &str,
        subtitle: &str,
        publisher: &str,
        language: &str,
        template_id: &str,
    ) -> Result<Self> {
        let title = title.trim();
        if title.is_empty() {
            return Err(CoreError::Validation(
                "El título del libro no puede estar vacío".to_string(),
            ));
        }
        let template = template_id.trim();
        let design = templates::design_for(template).ok_or_else(|| {
            CoreError::Validation(format!("La plantilla «{template}» no existe"))
        })?;

        let parent = parent_dir.as_ref();
        fs::create_dir_all(parent).with_path(parent)?;
        let parent = fs::canonicalize(parent).with_path(parent)?;
        let folder_name = slugify(title);
        let root = parent.join(&folder_name);
        if root.exists() {
            return Err(CoreError::ProjectExists(root));
        }

        for dir in ["chapters", "assets", "refs", "research", ".history"] {
            let path = root.join(dir);
            fs::create_dir_all(&path).with_path(&path)?;
        }

        let author = if author.trim().is_empty() {
            "Anónimo".to_string()
        } else {
            author.trim().to_string()
        };
        let year = chrono::Local::now()
            .format("%Y")
            .to_string()
            .parse::<i32>()
            .unwrap_or(2026);
        let book = BookMeta {
            title: title.to_string(),
            subtitle: subtitle.trim().to_string(),
            author,
            publisher: publisher.trim().to_string(),
            year,
            language: if language.trim().is_empty() {
                "es".to_string()
            } else {
                language.trim().to_string()
            },
            ..BookMeta::default()
        };
        let mut project_info = ProjectInfo::default();
        project_info.template_id = template.to_string();
        let meta = ProjectFile {
            project: project_info,
            book: book.clone(),
            design,
        };

        let seed = templates::seed_for(template, &book).ok_or_else(|| {
            CoreError::Validation(format!("No se pudo preparar la plantilla «{template}»"))
        })?;

        let project = Self {
            root: root.clone(),
            meta,
            outline: seed.outline,
            documents: seed.documents,
            research: Vec::new(),
            references: Vec::new(),
        };

        project.validate_outline()?;
        project.write_meta()?;
        project.write_outline()?;
        for (id, doc) in &project.documents {
            let stored = StoredDocument::new(id.clone(), doc.clone());
            let json = serde_json::to_vec_pretty(&stored)
                .map_err(|e| CoreError::Serialize(e.to_string()))?;
            atomic_write(&project.document_path(id)?, &json)?;
        }
        // Un README mínimo hace que la carpeta sea autoexplicativa y amigable
        // con Git sin imponer ninguna herramienta externa.
        let _ = atomic_write(&root.join("README.md"), project_readme(&project.meta).as_bytes());
        Ok(project)
    }

    /// Abre un proyecto existente y carga todos sus documentos.
    pub fn load(root: impl AsRef<Path>) -> Result<Self> {
        let root = fs::canonicalize(root.as_ref()).with_path(root.as_ref())?;
        let current_meta = root.join("signatura.toml");
        let legacy_meta = root.join("project.toml");
        let meta_path = if current_meta.is_file() {
            current_meta
        } else {
            legacy_meta
        };
        if !meta_path.is_file() {
            return Err(CoreError::InvalidProject(format!(
                "la carpeta no contiene signatura.toml ({})",
                root.display()
            )));
        }
        let meta_text = fs::read_to_string(&meta_path).with_path(&meta_path)?;
        let meta: ProjectFile = toml::from_str(&meta_text).map_err(|e| CoreError::Parse {
            path: meta_path.clone(),
            message: e.message().to_string(),
        })?;
        if meta.project.schema_version > 1 {
            return Err(CoreError::InvalidProject(format!(
                "el proyecto usa el esquema {} y esta versión de Signatura sólo entiende hasta el 1",
                meta.project.schema_version
            )));
        }

        let outline_rel = if meta.project.outline_file.trim().is_empty() {
            "outline.json"
        } else {
            meta.project.outline_file.as_str()
        };
        let outline_path = root.join(outline_rel);
        let outline_text = fs::read_to_string(&outline_path).with_path(&outline_path)?;
        let outline: Outline = serde_json::from_str(&outline_text).map_err(|e| CoreError::Parse {
            path: outline_path.clone(),
            message: e.to_string(),
        })?;

        let mut project = Self {
            root,
            meta,
            outline,
            documents: HashMap::new(),
            research: Vec::new(),
            references: Vec::new(),
        };
        project.validate_outline()?;
        project.load_research()?;
        project.load_references()?;

        let doc_ids = project.outline.doc_ids();
        for id in doc_ids {
            let path = project.document_path(&id)?;
            if !path.exists() {
                // Un archivo ausente se recupera como documento vacío; no se
                // sobrescribe hasta que el usuario escriba.
                project.documents.insert(id, ProseDoc::empty());
                continue;
            }
            let text = fs::read_to_string(&path).with_path(&path)?;
            let stored: StoredDocument =
                serde_json::from_str(&text).map_err(|e| CoreError::Parse {
                    path: path.clone(),
                    message: e.to_string(),
                })?;
            project.documents.insert(id, stored.document);
        }
        Ok(project)
    }

    pub fn folder_name(&self) -> String {
        self.root
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "libro".to_string())
    }

    pub fn payload(&self, fonts: Vec<String>) -> ProjectPayload {
        ProjectPayload {
            root: self.root.to_string_lossy().to_string(),
            folder_name: self.folder_name(),
            meta: self.meta.clone(),
            outline: self.outline.clone(),
            documents: self.documents.clone(),
            research: self.research.clone(),
            references: self.references.clone(),
            fonts,
        }
    }

    /// Resume un libro en disco sin abrirlo en la sesión activa.
    ///
    /// Lee metadatos, árbol y capítulos para alimentar la estantería de la
    /// pantalla de inicio (portada, palabras, capítulos y un extracto breve).
    pub fn summarize(root: impl AsRef<Path>) -> Result<ProjectSummary> {
        let mut target = root.as_ref().to_path_buf();
        if target.is_file() {
            if let Some(parent) = target.parent() {
                target = parent.to_path_buf();
            }
        }
        let root = fs::canonicalize(&target).with_path(&target)?;

        let current_meta = root.join("signatura.toml");
        let legacy_meta = root.join("project.toml");
        let meta_path = if current_meta.is_file() {
            current_meta
        } else {
            legacy_meta
        };
        if !meta_path.is_file() {
            return Err(CoreError::InvalidProject(format!(
                "la carpeta no contiene signatura.toml ({})",
                root.display()
            )));
        }
        let meta_text = fs::read_to_string(&meta_path).with_path(&meta_path)?;
        let meta: ProjectFile = toml::from_str(&meta_text).map_err(|e| CoreError::Parse {
            path: meta_path.clone(),
            message: e.message().to_string(),
        })?;

        let outline_rel = if meta.project.outline_file.trim().is_empty() {
            "outline.json"
        } else {
            meta.project.outline_file.as_str()
        };
        let outline_path = root.join(outline_rel);
        let outline_text = fs::read_to_string(&outline_path).with_path(&outline_path)?;
        let outline: Outline = serde_json::from_str(&outline_text).map_err(|e| CoreError::Parse {
            path: outline_path.clone(),
            message: e.to_string(),
        })?;

        let mut words = 0u64;
        let mut chapters = 0usize;
        let mut scenes = 0usize;
        let mut latest = meta.project.updated_at.clone();
        let mut excerpt = String::new();
        let chapters_dir = root.join("chapters");
        summarize_nodes(
            &outline.nodes,
            &chapters_dir,
            &mut words,
            &mut chapters,
            &mut scenes,
            &mut latest,
            &mut excerpt,
        );

        let folder_name = root
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| meta.book.title.clone());

        // La miniatura necesita la imagen de fondo embebida: en el inicio no hay
        // una sesión de libro abierta que pueda leer `assets/`.
        let cover_image = if meta.design.cover.background_image.trim().is_empty() {
            String::new()
        } else {
            read_asset_data_url(&root, &meta.design.cover.background_image).unwrap_or_default()
        };

        Ok(ProjectSummary {
            root: root.to_string_lossy().to_string(),
            folder_name,
            title: meta.book.title.clone(),
            subtitle: meta.book.subtitle.clone(),
            author: meta.book.author.clone(),
            publisher: meta.book.publisher.clone(),
            year: meta.book.year,
            template_id: meta.project.template_id.clone(),
            updated_at: latest,
            words,
            chapters,
            scenes,
            excerpt,
            cover_background: meta.design.cover.background,
            cover_background_image: meta.design.cover.background_image.clone(),
            cover_image,
            cover_layers: meta.design.cover.layers.clone(),
        })
    }

    // ------------------------------------------------------------------
    // Rutas
    // ------------------------------------------------------------------

    pub fn chapters_dir(&self) -> PathBuf {
        self.root.join("chapters")
    }

    pub fn document_path(&self, id: &str) -> Result<PathBuf> {
        if !is_safe_id(id) {
            return Err(CoreError::Validation(format!(
                "Identificador de documento no seguro: «{id}»"
            )));
        }
        Ok(self.chapters_dir().join(format!("{id}.json")))
    }

    fn outline_path(&self) -> PathBuf {
        self.root.join("outline.json")
    }

    fn meta_path(&self) -> PathBuf {
        self.root.join("signatura.toml")
    }

    // ------------------------------------------------------------------
    // Metadatos y documentos
    // ------------------------------------------------------------------

    /// Guarda `signatura.toml` con los nuevos metadatos y diseño.
    pub fn save_meta(&mut self, mut meta: ProjectFile) -> Result<()> {
        if meta.book.title.trim().is_empty() {
            return Err(CoreError::Validation(
                "El título del libro no puede estar vacío".to_string(),
            ));
        }
        if meta.book.author.trim().is_empty() {
            return Err(CoreError::Validation(
                "El autor del libro no puede estar vacío".to_string(),
            ));
        }
        // El frontend nunca decide identidad ni fechas de creación.
        meta.project.id = self.meta.project.id.clone();
        meta.project.created_at = self.meta.project.created_at.clone();
        meta.project.schema_version = 1;
        meta.project.outline_file = "outline.json".to_string();
        meta.project.chapters_dir = "chapters".to_string();
        if meta.project.template_id.trim().is_empty() {
            meta.project.template_id = self.meta.project.template_id.clone();
        }
        meta.book.title = meta.book.title.trim().to_string();
        meta.book.author = meta.book.author.trim().to_string();
        sanitize_design(&mut meta.design);
        meta.project.updated_at = now_iso();

        self.snapshot_existing(&self.meta_path(), "project", "project", ".toml")?;
        self.meta = meta;
        self.write_meta()
    }

    /// Guarda un documento de forma atómica. Los nodos generados (portada,
    /// índice) y las partes no tienen archivo propio.
    pub fn save_document(&mut self, id: &str, document: ProseDoc) -> Result<()> {
        let node = self
            .outline
            .find(id)
            .ok_or_else(|| CoreError::NotFound(format!("elemento {id}")))?;
        if !node.kind.has_document() {
            return Err(CoreError::Validation(format!(
                "«{}» no tiene un documento editable",
                node.ui_title()
            )));
        }
        if document.node_type != "doc" {
            return Err(CoreError::Validation(
                "El documento debe ser un nodo ProseMirror de tipo «doc»".to_string(),
            ));
        }
        if self.documents.get(id) == Some(&document) {
            return Ok(());
        }
        let path = self.document_path(id)?;
        self.snapshot_existing(&path, "chapters", id, ".json")?;
        let stored = StoredDocument::new(id.to_string(), document.clone());
        let json = serde_json::to_vec_pretty(&stored)
            .map_err(|e| CoreError::Serialize(e.to_string()))?;
        atomic_write(&path, &json)?;
        self.documents.insert(id.to_string(), document);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Operaciones del árbol
    // ------------------------------------------------------------------

    pub fn add_node(
        &mut self,
        parent: Option<&str>,
        kind: NodeKind,
        title: impl Into<String>,
    ) -> Result<String> {
        let id = self.outline.create_node(parent, kind, title, None)?;
        if kind.has_document() {
            let doc = ProseDoc::empty();
            let stored = StoredDocument::new(id.clone(), doc.clone());
            let json = serde_json::to_vec_pretty(&stored)
                .map_err(|e| CoreError::Serialize(e.to_string()))?;
            atomic_write(&self.document_path(&id)?, &json)?;
            self.documents.insert(id.clone(), doc);
        }
        if let Err(err) = self.write_outline_and_touch() {
            // Rollback lógico para no dejar el árbol en memoria divergente.
            let _ = self.outline.delete_node(&id);
            self.documents.remove(&id);
            return Err(err);
        }
        Ok(id)
    }

    pub fn rename_node(&mut self, id: &str, title: impl Into<String>) -> Result<()> {
        self.outline.rename(id, title)?;
        self.write_outline_and_touch()
    }

    pub fn set_notes(&mut self, id: &str, notes: impl Into<String>) -> Result<()> {
        self.outline.set_notes(id, notes)?;
        self.write_outline_and_touch()
    }

    pub fn set_include(&mut self, id: &str, include: bool) -> Result<()> {
        self.outline.set_include(id, include)?;
        self.write_outline_and_touch()
    }

    pub fn delete_node(&mut self, id: &str) -> Result<()> {
        let doc_ids = self.outline.delete_node(id)?;
        for doc_id in doc_ids {
            self.documents.remove(&doc_id);
            if let Ok(path) = self.document_path(&doc_id) {
                match fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(source) => return Err(CoreError::Io { path, source }),
                }
            }
        }
        self.write_outline_and_touch()
    }

    /// Mueve un nodo. `index` es la posición final tras extraerlo de su lugar.
    pub fn move_node(&mut self, id: &str, parent: Option<&str>, index: usize) -> Result<()> {
        self.outline.move_node(id, parent, index)?;
        self.write_outline_and_touch()
    }

    // ------------------------------------------------------------------
    // Internos de escritura
    // ------------------------------------------------------------------

    fn write_meta(&self) -> Result<()> {
        let body = toml::to_string_pretty(&self.meta)
            .map_err(|e| CoreError::Serialize(e.to_string()))?;
        let header = format!(
            "# Signatura · signatura.toml\n# Libro: {}\n# Este archivo es portable y legible; puedes versionarlo con Git.\n\n",
            self.meta.book.title.replace('\n', " ")
        );
        atomic_write(&self.meta_path(), format!("{header}{body}").as_bytes())
    }

    fn write_outline(&self) -> Result<()> {
        let mut outline = self.outline.clone();
        outline.version = 1;
        let mut text = serde_json::to_string_pretty(&outline)
            .map_err(|e| CoreError::Serialize(e.to_string()))?;
        text.push('\n');
        atomic_write(&self.outline_path(), text.as_bytes())
    }

    fn write_outline_and_touch(&mut self) -> Result<()> {
        self.meta.project.updated_at = now_iso();
        self.write_outline()?;
        let meta_body = toml::to_string_pretty(&self.meta)
            .map_err(|e| CoreError::Serialize(e.to_string()))?;
        let header = format!(
            "# Signatura · signatura.toml\n# Libro: {}\n# Este archivo es portable y legible; puedes versionarlo con Git.\n\n",
            self.meta.book.title.replace('\n', " ")
        );
        atomic_write(&self.meta_path(), format!("{header}{meta_body}").as_bytes())
    }

    /// Valida ids, duplicados y reglas de anidación del árbol cargado.
    fn validate_outline(&self) -> Result<()> {
        let mut seen = HashSet::new();
        fn rec(
            nodes: &[OutlineNode],
            parent: Option<NodeKind>,
            seen: &mut HashSet<String>,
        ) -> Result<()> {
            for node in nodes {
                if !is_safe_id(&node.id) {
                    return Err(CoreError::InvalidProject(format!(
                        "identificador no seguro en el árbol: «{}»",
                        node.id
                    )));
                }
                if !seen.insert(node.id.clone()) {
                    return Err(CoreError::InvalidProject(format!(
                        "identificador duplicado en el árbol: {}",
                        node.id
                    )));
                }
                if !node.kind.allowed_under(parent) {
                    return Err(CoreError::InvalidProject(format!(
                        "«{}» ({}) está anidado en un lugar no permitido",
                        node.title,
                        node.kind.label()
                    )));
                }
                rec(&node.children, Some(node.kind), seen)?;
            }
            Ok(())
        }
        rec(&self.outline.nodes, None, &mut seen)
    }

    // ------------------------------------------------------------------
    // Imágenes y assets
    // ------------------------------------------------------------------

    /// Copia bytes de una imagen al `assets/` del libro con un nombre único y
    /// seguro. Devuelve la ruta relativa portable para guardarla en los
    /// documentos. Valida extensión y peso antes de tocar el disco.
    pub fn import_asset_bytes(&self, filename: &str, bytes: &[u8]) -> Result<ImportedAsset> {
        if bytes.is_empty() {
            return Err(CoreError::Validation(
                "La imagen está vacía; elige otro archivo.".to_string(),
            ));
        }
        if bytes.len() as u64 > ASSET_MAX_BYTES {
            return Err(CoreError::Validation(format!(
                "La imagen pesa {} MB y el máximo permitido es {} MB.",
                bytes.len() / (1024 * 1024),
                ASSET_MAX_BYTES / (1024 * 1024)
            )));
        }
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !ASSET_EXTENSIONS.contains(&ext.as_str()) {
            return Err(CoreError::Validation(format!(
                "El formato «.{ext}» no es una imagen compatible (png, jpg, gif, webp o svg)."
            )));
        }

        let stem = Path::new(filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(slugify)
            .unwrap_or_default();
        let stem = if stem.is_empty() { "imagen".to_string() } else { stem };

        let assets_dir = self.root.join("assets");
        fs::create_dir_all(&assets_dir).with_path(&assets_dir)?;

        // Nombre único: base legible + sufijo aleatorio, sin colisiones.
        let mut name = String::new();
        for _ in 0..32 {
            let candidate = format!("{stem}-{}.{ext}", short_id());
            if !assets_dir.join(&candidate).exists() {
                name = candidate;
                break;
            }
        }
        if name.is_empty() {
            return Err(CoreError::Validation(
                "No se pudo generar un nombre único para la imagen.".to_string(),
            ));
        }

        let target = assets_dir.join(&name);
        atomic_write(&target, bytes)?;
        Ok(ImportedAsset {
            path: format!("assets/{name}"),
            name,
            bytes: bytes.len(),
        })
    }

    /// Importa una imagen ya existente en disco (por ejemplo, elegida con el
    /// selector de archivos) copiándola de forma segura al `assets/`.
    pub fn import_asset_path(&self, source: &Path) -> Result<ImportedAsset> {
        if !source.is_file() {
            return Err(CoreError::NotFound(format!(
                "el archivo {} no existe",
                source.display()
            )));
        }
        let bytes = fs::read(source).with_path(source)?;
        let filename = source
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("imagen");
        self.import_asset_bytes(filename, &bytes)
    }

    /// Devuelve una imagen de `assets/` como data URL para mostrarla en el
    /// editor. Sólo permite rutas dentro de la carpeta `assets/` del libro
    /// abierto; cualquier otra ruta se rechaza.
    pub fn asset_data_url(&self, rel_path: &str) -> Result<String> {
        read_asset_data_url(&self.root, rel_path)
    }

    /// Importa una imagen recibida como base64 (arrastre y portapapeles del
    /// editor web). Decodifica, valida y copia al `assets/`.
    pub fn import_asset_base64(&self, filename: &str, data_base64: &str) -> Result<ImportedAsset> {
        // Acepta también el prefijo de data URL («data:image/png;base64,…»).
        let payload = data_base64
            .split_once(',')
            .filter(|(prefix, _)| prefix.starts_with("data:"))
            .map(|(_, rest)| rest)
            .unwrap_or(data_base64);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(payload.trim())
            .map_err(|e| {
                CoreError::Validation(format!("Los datos de la imagen no son un base64 válido: {e}"))
            })?;
        self.import_asset_bytes(filename, &bytes)
    }

    // ------------------------------------------------------------------
    // Investigación y fichas
    // ------------------------------------------------------------------

    pub fn research_dir(&self) -> PathBuf {
        self.root.join("research")
    }

    pub fn research_card_path(&self, id: &str) -> Result<PathBuf> {
        if !is_safe_id(id) {
            return Err(CoreError::Validation(format!(
                "Identificador de ficha no seguro: «{id}»"
            )));
        }
        Ok(self.research_dir().join(format!("{id}.json")))
    }

    /// Crea una ficha nueva, la escribe en `research/` y la añade en memoria.
    pub fn add_research_card(
        &mut self,
        kind: ResearchKind,
        title: impl Into<String>,
    ) -> Result<ResearchCard> {
        let card = ResearchCard::new(kind, title);
        let dir = self.research_dir();
        fs::create_dir_all(&dir).with_path(&dir)?;
        let json = serde_json::to_vec_pretty(&StoredCard::new(card.clone()))
            .map_err(|e| CoreError::Serialize(e.to_string()))?;
        atomic_write(&self.research_card_path(&card.id)?, &json)?;
        self.research.push(card.clone());
        Ok(card)
    }

    /// Guarda (crea o actualiza) una ficha. La identidad y la fecha de
    /// creación las decide el núcleo, nunca la interfaz.
    pub fn save_research_card(&mut self, mut card: ResearchCard) -> Result<()> {
        let existing = self.research.iter().find(|c| c.id == card.id);
        card.created_at = existing
            .map(|c| c.created_at.clone())
            .unwrap_or_else(now_iso);
        card.updated_at = now_iso();
        let json = serde_json::to_vec_pretty(&StoredCard::new(card.clone()))
            .map_err(|e| CoreError::Serialize(e.to_string()))?;
        atomic_write(&self.research_card_path(&card.id)?, &json)?;
        match self.research.iter_mut().find(|c| c.id == card.id) {
            Some(slot) => *slot = card.clone(),
            None => self.research.push(card.clone()),
        }
        Ok(())
    }

    /// Elimina una ficha y su archivo.
    pub fn delete_research_card(&mut self, id: &str) -> Result<()> {
        let path = self.research_card_path(id)?;
        self.research.retain(|c| c.id != id);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(CoreError::Io { path, source }),
        }
    }

    /// Carga las fichas desde `research/`. Una carpeta ausente (proyectos
    /// antiguos) se trata como ninguna ficha.
    fn load_research(&mut self) -> Result<()> {
        let dir = self.research_dir();
        if !dir.is_dir() {
            self.research = Vec::new();
            return Ok(());
        }
        let mut cards = Vec::new();
        for entry in fs::read_dir(&dir).with_path(&dir)? {
            let entry = entry.with_path(&dir)?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let text = fs::read_to_string(&path).with_path(&path)?;
            let stored: StoredCard = serde_json::from_str(&text).map_err(|e| CoreError::Parse {
                path: path.clone(),
                message: e.to_string(),
            })?;
            cards.push(stored.card);
        }
        cards.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        self.research = cards;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Bibliografía y referencias
    // ------------------------------------------------------------------

    fn reference_library_path(&self) -> PathBuf {
        self.root.join("refs").join("references.json")
    }

    fn write_reference_library(&self) -> Result<()> {
        let library = ReferenceLibrary {
            version: 1,
            references: self.references.clone(),
        };
        let json = serde_json::to_vec_pretty(&library)
            .map_err(|e| CoreError::Serialize(e.to_string()))?;
        atomic_write(&self.reference_library_path(), &json)
    }

    /// Carga las fuentes desde `refs/references.json`. Un archivo ausente
    /// (proyectos antiguos) se trata como biblioteca vacía.
    fn load_references(&mut self) -> Result<()> {
        let path = self.reference_library_path();
        if !path.is_file() {
            self.references = Vec::new();
            return Ok(());
        }
        let text = fs::read_to_string(&path).with_path(&path)?;
        let library: ReferenceLibrary =
            serde_json::from_str(&text).map_err(|e| CoreError::Parse {
                path: path.clone(),
                message: e.to_string(),
            })?;
        self.references = library.references;
        Ok(())
    }

    /// Guarda (crea o actualiza) una fuente y persiste la biblioteca completa.
    pub fn save_reference(&mut self, mut reference: Reference) -> Result<()> {
        if reference.id.trim().is_empty() || !is_safe_id(&reference.id) {
            reference.id = crate::model::new_id();
        }
        match self.references.iter_mut().find(|r| r.id == reference.id) {
            Some(slot) => *slot = reference,
            None => self.references.push(reference),
        }
        self.write_reference_library()
    }

    /// Elimina una fuente por id y persiste la biblioteca.
    pub fn delete_reference(&mut self, id: &str) -> Result<()> {
        self.references.retain(|r| r.id != id);
        self.write_reference_library()
    }

    /// Importa un texto BibTeX. Las entradas con la misma `cite_key` que una
    /// fuente existente actualizan sus datos; el resto se añade. Devuelve el
    /// número de entradas importadas.
    pub fn import_bibtex(&mut self, text: &str) -> Result<usize> {
        let imported = parse_bibtex(text);
        let count = imported.len();
        for mut incoming in imported {
            if incoming.cite_key.trim().is_empty() {
                let suffix: String = incoming.id.chars().take(6).collect();
                incoming.cite_key = format!("ref{suffix}");
            }
            match self
                .references
                .iter_mut()
                .find(|r| r.cite_key == incoming.cite_key)
            {
                Some(existing) => {
                    let id = existing.id.clone();
                    *existing = incoming;
                    existing.id = id;
                }
                None => {
                    // Garantiza claves únicas aunque el .bib las repita.
                    while self.references.iter().any(|r| r.cite_key == incoming.cite_key) {
                        incoming.cite_key = format!("{}x", incoming.cite_key);
                    }
                    self.references.push(incoming);
                }
            }
        }
        self.write_reference_library()?;
        Ok(count)
    }

    /// Exporta toda la biblioteca como texto BibTeX.
    pub fn export_bibtex(&self) -> String {
        library_to_bibtex(&ReferenceLibrary {
            version: 1,
            references: self.references.clone(),
        })
    }

    // ------------------------------------------------------------------
    // Copias de seguridad locales
    // ------------------------------------------------------------------

    /// Antes de sobrescribir un archivo, guarda una copia en `.history/` si ha
    /// pasado el intervalo mínimo. Se conservan las últimas N copias.
    fn snapshot_existing(
        &self,
        source: &Path,
        bucket: &str,
        id: &str,
        extension: &str,
    ) -> Result<()> {
        if !source.is_file() {
            return Ok(());
        }
        let dir = self.root.join(HISTORY_DIR).join(bucket);
        let dir = if bucket == "project" { dir } else { dir.join(id) };
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries.filter_map(std::result::Result::ok).collect::<Vec<_>>(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(source) => return Err(CoreError::Io { path: dir, source }),
        };

        let now = SystemTime::now();
        let is_recent = entries.iter().any(|entry| {
            entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|modified| now.duration_since(modified).ok())
                .is_some_and(|age| age < SNAPSHOT_INTERVAL)
        });
        if is_recent {
            return Ok(());
        }

        fs::create_dir_all(&dir).with_path(&dir)?;
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ");
        let target = dir.join(format!("{stamp}{extension}"));
        let bytes = fs::read(source).with_path(source)?;
        atomic_write(&target, &bytes)?;

        // Retención: conservar sólo las copias más recientes.
        let mut files: Vec<(SystemTime, PathBuf)> = fs::read_dir(&dir)
            .with_path(&dir)?
            .filter_map(std::result::Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                let modified = entry.metadata().ok()?.modified().ok()?;
                Some((modified, path))
            })
            .collect();
        files.sort_by_key(|(modified, _)| *modified);
        if files.len() > MAX_SNAPSHOTS_PER_FILE {
            for (_, old) in files.iter().take(files.len() - MAX_SNAPSHOTS_PER_FILE) {
                let _ = fs::remove_file(old);
            }
        }
        Ok(())
    }

    /// Crea una instantánea manual de todo el libro en `.history/snapshots/`.
    /// Devuelve la ruta de la carpeta creada.
    pub fn create_snapshot(&self, label: Option<&str>) -> Result<PathBuf> {
        let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%3fZ");
        let suffix = label
            .map(slugify)
            .filter(|s| !s.is_empty())
            .map(|s| format!("-{s}"))
            .unwrap_or_default();
        let target = self
            .root
            .join(HISTORY_DIR)
            .join("snapshots")
            .join(format!("{stamp}{suffix}"));
        fs::create_dir_all(&target).with_path(&target)?;
        for item in ["signatura.toml", "project.toml", "outline.json"] {
            let src = self.root.join(item);
            if src.is_file() {
                let bytes = fs::read(&src).with_path(&src)?;
                atomic_write(&target.join(item), &bytes)?;
            }
        }
        let chapters_out = target.join("chapters");
        fs::create_dir_all(&chapters_out).with_path(&chapters_out)?;
        for id in self.outline.doc_ids() {
            let src = self.document_path(&id)?;
            if src.is_file() {
                let bytes = fs::read(&src).with_path(&src)?;
                atomic_write(&chapters_out.join(format!("{id}.json")), &bytes)?;
            }
        }
        let research_out = target.join("research");
        fs::create_dir_all(&research_out).with_path(&research_out)?;
        for card in &self.research {
            let src = self.research_card_path(&card.id)?;
            if src.is_file() {
                let bytes = fs::read(&src).with_path(&src)?;
                atomic_write(&research_out.join(format!("{}.json", card.id)), &bytes)?;
            }
        }
        let library_src = self.reference_library_path();
        if library_src.is_file() {
            let refs_out = target.join("refs");
            fs::create_dir_all(&refs_out).with_path(&refs_out)?;
            let bytes = fs::read(&library_src).with_path(&library_src)?;
            atomic_write(&refs_out.join("references.json"), &bytes)?;
        }
        Ok(target)
    }
}

/// Escritura atómica: archivo temporal en el mismo directorio, `fsync` y
/// reemplazo. En Windows `persist` usa reemplazo atómico cuando es posible.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or_else(|| {
        CoreError::Validation(format!("La ruta {} no tiene carpeta padre", path.display()))
    })?;
    fs::create_dir_all(parent).with_path(parent)?;
    let mut tmp = NamedTempFile::new_in(parent).with_path(parent)?;
    tmp.write_all(bytes).with_path(path)?;
    tmp.as_file().sync_all().with_path(path)?;
    tmp.persist(path).map_err(|e| CoreError::Io {
        path: path.to_path_buf(),
        source: e.error,
    })?;
    Ok(())
}

/// Convierte un título en un nombre de carpeta seguro y legible.
pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.chars() {
        let mapped = fold_char(ch);
        match mapped {
            Some(c) => {
                out.push(c);
                last_dash = false;
            }
            None => {
                if !last_dash && !out.is_empty() {
                    out.push('-');
                    last_dash = true;
                }
            }
        }
    }
    let mut slug: String = out.trim_matches('-').chars().take(64).collect();
    slug = slug.trim_end_matches('-').to_string();
    if slug.is_empty() {
        slug = "libro-sin-titulo".to_string();
    }
    if is_reserved_windows_name(&slug) {
        slug = format!("libro-{slug}");
    }
    slug
}

fn fold_char(ch: char) -> Option<char> {
    let lower = ch.to_ascii_lowercase();
    let folded = match ch {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' | 'Á' | 'À' | 'Ä' | 'Â' | 'Ã' | 'Å' => 'a',
        'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
        'ñ' | 'Ñ' => 'n',
        'ç' | 'Ç' => 'c',
        c if c.is_ascii_alphanumeric() => lower,
        _ => return None,
    };
    Some(folded)
}

fn is_reserved_windows_name(slug: &str) -> bool {
    let upper = slug.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    )
}

fn sanitize_design(design: &mut DesignConfig) {
    let p = &mut design.page;
    p.custom_width_mm = p.custom_width_mm.clamp(80.0, 500.0);
    p.custom_height_mm = p.custom_height_mm.clamp(80.0, 500.0);
    p.margin_top_mm = p.margin_top_mm.clamp(5.0, 80.0);
    p.margin_bottom_mm = p.margin_bottom_mm.clamp(5.0, 80.0);
    p.margin_inside_mm = p.margin_inside_mm.clamp(5.0, 80.0);
    p.margin_outside_mm = p.margin_outside_mm.clamp(5.0, 80.0);
    p.gutter_mm = p.gutter_mm.clamp(0.0, 30.0);

    let t = &mut design.typography;
    if t.body_font.trim().is_empty() {
        t.body_font = "Libertinus Serif".to_string();
    }
    if t.heading_font.trim().is_empty() {
        t.heading_font = t.body_font.clone();
    }
    if t.mono_font.trim().is_empty() {
        t.mono_font = "DejaVu Sans Mono".to_string();
    }
    t.body_font = t.body_font.trim().to_string();
    t.heading_font = t.heading_font.trim().to_string();
    t.mono_font = t.mono_font.trim().to_string();
    t.body_size_pt = t.body_size_pt.clamp(7.0, 20.0);
    t.line_height = t.line_height.clamp(1.1, 2.4);
    t.paragraph_spacing_em = t.paragraph_spacing_em.clamp(0.0, 2.5);
    t.first_line_indent_em = t.first_line_indent_em.clamp(0.0, 5.0);
}

fn project_readme(meta: &ProjectFile) -> String {
    format!(
        "# {}\n\n{}\n\nEste libro se edita con **Signatura**. La carpeta es portable:\n\n- `signatura.toml`: metadatos, diseño de página y tipografía.\n- `outline.json`: estructura de partes, capítulos, escenas y preliminares.\n- `chapters/`: un archivo JSON de ProseMirror por documento editable.\n- `assets/`: imágenes e ilustraciones.\n- `refs/`: biblioteca de referencias (`references.json`) y `.bib` opcionales.\n- `research/`: fichas de personajes, lugares, líneas de tiempo y notas.\n- `.history/`: copias de seguridad locales generadas automáticamente.\n\nPuedes respaldar o versionar esta carpeta con Git sin ninguna herramienta adicional.\n",
        meta.book.title,
        meta.book.author
    )
}

/// Exporta utilidades internas usadas por pruebas y por la capa Tauri.
pub use crate::outline as tree;

/// Lee una imagen de `assets/` y la devuelve como data URL.
///
/// Sólo acepta rutas dentro de `assets/` del proyecto; el resto se rechaza
/// para no exponer archivos ajenos al libro.
fn read_asset_data_url(root: &Path, rel_path: &str) -> Result<String> {
    let normalized = rel_path.trim().replace('\\', "/");
    if normalized.is_empty()
        || normalized.split('/').any(|part| part == "..")
        || !normalized.starts_with("assets/")
    {
        return Err(CoreError::Validation(format!(
            "La imagen debe estar dentro de assets/: «{rel_path}»"
        )));
    }
    let path = root.join(&normalized);
    let bytes = fs::read(&path).with_path(&path)?;
    let mime = match Path::new(&normalized)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        other => {
            return Err(CoreError::Validation(format!(
                "El formato «.{other}» no es una imagen compatible."
            )))
        }
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:{mime};base64,{encoded}"))
}

/// Recorre el árbol para el resumen ligero de la pantalla de inicio: suma
/// palabras, cuenta capítulos y escenas, sigue la fecha más reciente y guarda
/// el primer texto del cuerpo como extracto.
#[allow(clippy::too_many_arguments)]
fn summarize_nodes(
    nodes: &[OutlineNode],
    chapters_dir: &Path,
    words: &mut u64,
    chapters: &mut usize,
    scenes: &mut usize,
    latest: &mut String,
    excerpt: &mut String,
) {
    for node in nodes {
        match node.kind {
            NodeKind::Chapter => *chapters += 1,
            NodeKind::Scene => *scenes += 1,
            _ => {}
        }
        if node.kind.has_document() && is_safe_id(&node.id) {
            let path = chapters_dir.join(format!("{}.json", node.id));
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(stored) = serde_json::from_str::<StoredDocument>(&text) {
                    *words += stored.document.stats().words;
                    if stored.updated_at > *latest {
                        *latest = stored.updated_at.clone();
                    }
                    // El extracto sale del primer cuerpo con texto (capítulos,
                    // escenas o apéndices), no de los créditos ni la dedicatoria.
                    if excerpt.is_empty()
                        && matches!(
                            node.kind,
                            NodeKind::Chapter | NodeKind::Scene | NodeKind::Appendix
                        )
                    {
                        let plain = stored.document.plain_text();
                        let normalized = plain.split_whitespace().collect::<Vec<_>>().join(" ");
                        if !normalized.is_empty() {
                            *excerpt = truncate_excerpt(&normalized, 150);
                        }
                    }
                }
            }
        }
        summarize_nodes(
            &node.children,
            chapters_dir,
            words,
            chapters,
            scenes,
            latest,
            excerpt,
        );
    }
}

/// Recorta un texto a `max` caracteres respetando palabras y con elipsis.
fn truncate_excerpt(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out = String::new();
    for word in text.split_whitespace() {
        let extra = if out.is_empty() {
            word.chars().count()
        } else {
            word.chars().count() + 1
        };
        if out.chars().count() + extra > max {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::references::ReferenceKind;
    use crate::research::ResearchEvent;
    use tempfile::tempdir;

    #[test]
    fn slugifica_titulos_espanoles() {
        assert_eq!(slugify("Cien años de soledad"), "cien-anos-de-soledad");
        assert_eq!(slugify("  ¿Sueñan los androides?  "), "suenan-los-androides");
        assert_eq!(slugify("—"), "libro-sin-titulo");
        assert_eq!(slugify("CON"), "libro-con");
        assert_eq!(slugify("ÁÉÍÓÚ ÜÑÇ"), "aeiou-unc");
    }

    #[test]
    fn crea_estructura_portable_y_abre_metadatos_anteriores() {
        let parent = tempdir().unwrap();
        let project = Project::create(
            parent.path(),
            "Libro local",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();

        assert!(project.root.join("signatura.toml").is_file());
        assert!(project.root.join("chapters").is_dir());
        assert!(project.root.join("assets").is_dir());
        assert!(project.root.join("refs").is_dir());
        assert!(!project.root.join("project.toml").exists());

        fs::rename(
            project.root.join("signatura.toml"),
            project.root.join("project.toml"),
        )
        .unwrap();
        let reopened = Project::load(&project.root).unwrap();
        assert_eq!(reopened.meta.book.title, "Libro local");
    }

    #[test]
    fn importa_imagenes_al_assets_con_nombres_seguros() {
        let parent = tempdir().unwrap();
        let project = Project::create(
            parent.path(),
            "Libro assets",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();

        // Cabecera PNG; el contenido no se inspecciona, sólo la extensión.
        let png = b"\x89PNG\r\n\x1a\n".to_vec();
        let first = project.import_asset_bytes("Mi Foto.png", &png).unwrap();
        assert!(first.path.starts_with("assets/"));
        assert!(first.path.ends_with(".png"));
        assert!(project.root.join(&first.path).is_file());

        // El mismo nombre base produce un archivo distinto (nombre único).
        let second = project.import_asset_bytes("Mi Foto.png", &png).unwrap();
        assert_ne!(first.path, second.path);
        assert!(project.root.join(&second.path).is_file());

        // Extensiones no permitidas y datos vacíos se rechazan.
        assert!(project.import_asset_bytes("nota.txt", b"hola").is_err());
        assert!(project.import_asset_bytes("vacia.png", b"").is_err());

        // import_asset_path copia un archivo ya existente en disco.
        let src = parent.path().join("origen.png");
        fs::write(&src, &png).unwrap();
        let via_path = project.import_asset_path(&src).unwrap();
        assert!(project.root.join(&via_path.path).is_file());

        // import_asset_base64 decodifica y valida (incluido prefijo data URL).
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
        let via_b64 = project
            .import_asset_base64("portada.png", &b64)
            .unwrap();
        assert!(project.root.join(&via_b64.path).is_file());
        let via_data_url = project
            .import_asset_base64("portada.png", &format!("data:image/png;base64,{b64}"))
            .unwrap();
        assert!(project.root.join(&via_data_url.path).is_file());

        // asset_data_url devuelve un data URL sólo para rutas de assets/.
        let data_url = project.asset_data_url(&first.path).unwrap();
        assert!(data_url.starts_with("data:image/png;base64,"));
        assert!(project.asset_data_url("../signatura.toml").is_err());
        assert!(project.asset_data_url("chapters/x.json").is_err());
        assert!(project.asset_data_url("assets/no-existe.png").is_err());
    }

    #[test]
    fn gestiona_fichas_de_investigacion() {
        let parent = tempdir().unwrap();
        let mut project = Project::create(
            parent.path(),
            "Libro fichas",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();
        assert!(project.root.join("research").is_dir());
        assert!(project.research.is_empty());

        // Crear una ficha de personaje y una línea de tiempo.
        let person = project.add_research_card(ResearchKind::Character, "Aria").unwrap();
        let timeline = project.add_research_card(ResearchKind::Timeline, "Guerra").unwrap();
        assert_eq!(project.research.len(), 2);
        assert!(project
            .root
            .join(project.research_card_path(&person.id).unwrap())
            .is_file());

        // Actualizar: cambiar título y añadir un evento.
        let mut updated = person.clone();
        updated.title = "Aria la Roja".to_string();
        let mut event = ResearchEvent::new();
        event.title = "Nace".to_string();
        updated.events = vec![event];
        project.save_research_card(updated).unwrap();
        assert_eq!(
            project
                .research
                .iter()
                .find(|c| c.id == person.id)
                .unwrap()
                .title,
            "Aria la Roja"
        );

        // El archivo refleja el cambio y conserva la fecha de creación.
        let on_disk: StoredCard = serde_json::from_str(
            &fs::read_to_string(project.research_card_path(&person.id).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(on_disk.card.title, "Aria la Roja");
        assert_eq!(on_disk.card.events.len(), 1);
        assert_eq!(on_disk.card.created_at, person.created_at);

        // Eliminar la línea de tiempo borra su archivo.
        project.delete_research_card(&timeline.id).unwrap();
        assert_eq!(project.research.len(), 1);
        assert!(!project
            .root
            .join(project.research_card_path(&timeline.id).unwrap())
            .is_file());

        // Al reabrir el proyecto, las fichas persisten en disco.
        let reopened = Project::load(&project.root).unwrap();
        assert_eq!(reopened.research.len(), 1);
        assert_eq!(reopened.research[0].title, "Aria la Roja");
        assert_eq!(reopened.research[0].events.len(), 1);
    }

    #[test]
    fn gestiona_biblioteca_de_referencias() {
        let parent = tempdir().unwrap();
        let mut project = Project::create(
            parent.path(),
            "Libro refs",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();
        assert!(project.references.is_empty());

        // Importar un .bib pequeño.
        let bib = "@book{srv2020, author = {Silva, Ricardo}, title = {Maquetación}, publisher = {Ejemplo}, year = {2020}}\n@article{garcia2024, author = {García, Ana}, title = {Un estudio}, journal = {Revista}, year = {2024}}\n";
        let count = project.import_bibtex(bib).unwrap();
        assert_eq!(count, 2);
        assert_eq!(project.references.len(), 2);
        assert!(project.root.join("refs").join("references.json").is_file());

        // Reimportar el mismo .bib no duplica: la misma cite_key actualiza.
        project.import_bibtex(bib).unwrap();
        assert_eq!(project.references.len(), 2);

        // Exportar produce BibTeX con ambas entradas.
        let exported = project.export_bibtex();
        assert!(exported.contains("@book{srv2020,"));
        assert!(exported.contains("@article{garcia2024,"));

        // Añadir y eliminar una fuente suelta.
        let mut extra = Reference::new(ReferenceKind::Web);
        extra.cite_key = "webx".to_string();
        extra.title = "Web X".to_string();
        project.save_reference(extra.clone()).unwrap();
        assert_eq!(project.references.len(), 3);
        project.delete_reference(&extra.id).unwrap();
        assert_eq!(project.references.len(), 2);

        // Al reabrir el proyecto, la biblioteca persiste en disco.
        let reopened = Project::load(&project.root).unwrap();
        assert_eq!(reopened.references.len(), 2);
        assert!(reopened.references.iter().any(|r| r.cite_key == "srv2020"));
    }

    #[test]
    fn escritura_atomica_reemplaza_sin_corromper() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("archivo.txt");
        atomic_write(&path, b"primero").unwrap();
        atomic_write(&path, b"segundo").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "segundo");
        // No deben quedar temporales huérfanos.
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(std::result::Result::ok)
            .filter(|e| e.file_name() != "archivo.txt")
            .collect();
        assert!(leftovers.is_empty(), "quedaron temporales: {leftovers:?}");
    }

    #[test]
    fn resume_libros_para_la_estanteria_de_inicio() {
        let parent = tempdir().unwrap();
        let mut project = Project::create(
            parent.path(),
            "Libro resumen",
            "Autora",
            "Un subtítulo",
            "Editorial",
            "es",
            "novela_clasica",
        )
        .unwrap();

        fn first_scene(nodes: &[OutlineNode]) -> Option<String> {
            for node in nodes {
                if node.kind == NodeKind::Scene {
                    return Some(node.id.clone());
                }
                if let Some(found) = first_scene(&node.children) {
                    return Some(found);
                }
            }
            None
        }

        let scene_id = first_scene(&project.outline.nodes).unwrap();
        let frase = "Una frase breve para la vista previa del libro.";
        project
            .save_document(&scene_id, ProseDoc {
                node_type: "doc".to_string(),
                content: vec![ProseNode::paragraph(frase)],
            })
            .unwrap();

        let summary = Project::summarize(&project.root).unwrap();
        assert_eq!(summary.title, "Libro resumen");
        assert_eq!(summary.subtitle, "Un subtítulo");
        assert_eq!(summary.author, "Autora");
        assert_eq!(summary.publisher, "Editorial");
        assert_eq!(summary.template_id, "novela_clasica");
        assert_eq!(summary.chapters, 2);
        assert_eq!(summary.scenes, 2);
        assert_eq!(summary.excerpt, frase);
        assert_eq!(summary.cover_background, project.meta.design.cover.background);
        let expected_words: u64 = project
            .documents
            .values()
            .map(|document| document.stats().words)
            .sum();
        assert_eq!(summary.words, expected_words);
        assert!(summary.words >= 8);

        // Pasada la ruta del archivo de metadatos también se resuelve la carpeta.
        let from_meta = Project::summarize(project.root.join("signatura.toml")).unwrap();
        assert_eq!(from_meta.root, summary.root);

        // Una carpeta ajena no rompe la estantería: devuelve error legible.
        assert!(Project::summarize(parent.path()).is_err());
    }
}
