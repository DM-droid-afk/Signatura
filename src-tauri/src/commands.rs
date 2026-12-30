//! Comandos expuestos al frontend.
//!
//! Cada comando valida, delega en `signatura-core` y devuelve errores como
//! cadenas legibles. Las operaciones pesadas (Typst) se ejecutan en un hilo
//! bloqueante para no congelar la ventana.

use serde::{Deserialize, Serialize};
use signatura_core::model::*;
use signatura_core::docx;
use signatura_core::export;
use signatura_core::project::{atomic_write, Project};
use signatura_core::references::Reference;
use signatura_core::render;
use signatura_core::research::{ResearchCard, ResearchKind};
use signatura_core::templates;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use tauri::{AppHandle, Manager, State};

/// Sesión activa: como máximo un libro abierto a la vez.
#[derive(Default)]
pub struct AppState {
    session: Mutex<Option<Project>>,
}

impl AppState {
    fn lock(&self) -> Result<MutexGuard<'_, Option<Project>>, String> {
        self.session.lock().map_err(|_| {
            "El estado interno de la aplicación se bloqueó; reinicia Signatura.".to_string()
        })
    }

    fn snapshot(&self) -> Result<Project, String> {
        self.lock()?
            .clone()
            .ok_or_else(|| "No hay ningún libro abierto.".to_string())
    }

    fn with_project<T>(
        &self,
        action: impl FnOnce(&mut Project) -> signatura_core::Result<T>,
    ) -> Result<T, String> {
        let mut guard = self.lock()?;
        let project = guard
            .as_mut()
            .ok_or_else(|| "No hay ningún libro abierto.".to_string())?;
        action(project).map_err(|error| error.to_string())
    }
}

// ---------------------------------------------------------------------------
// Peticiones y respuestas
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectRequest {
    pub parent_dir: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub language: String,
    pub template_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddNodeRequest {
    #[serde(default)]
    pub parent: Option<String>,
    pub kind: NodeKind,
    #[serde(default)]
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveNodeRequest {
    pub id: String,
    #[serde(default)]
    pub parent: Option<String>,
    pub index: usize,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentRequest {
    pub id: String,
    pub document: ProseDoc,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOutcome {
    pub path: String,
    pub pages: usize,
    pub bytes: usize,
    pub warnings: Vec<String>,
    pub compile_ms: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeAdded {
    pub id: String,
    pub outline: Outline,
}

// ---------------------------------------------------------------------------
// Plantillas y sistema
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_templates() -> Vec<TemplateInfo> {
    templates::template_infos()
}

/// Carpeta por defecto donde se guardan los libros nuevos.
#[tauri::command]
pub fn default_projects_dir(app: AppHandle) -> Result<String, String> {
    let base = app
        .path()
        .document_dir()
        .or_else(|_| app.path().home_dir())
        .map_err(|error| format!("No se pudo localizar la carpeta de documentos: {error}"))?;
    let dir = base.join("Signatura");
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
pub fn available_fonts() -> Vec<String> {
    render::available_fonts()
}

// ---------------------------------------------------------------------------
// Proyecto
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn create_project(
    state: State<'_, AppState>,
    request: CreateProjectRequest,
) -> Result<ProjectPayload, String> {
    let parent = PathBuf::from(request.parent_dir.trim());
    if request.parent_dir.trim().is_empty() {
        return Err("Elige una carpeta donde guardar el libro.".to_string());
    }
    let project = Project::create(
        &parent,
        &request.title,
        &request.author,
        &request.subtitle,
        &request.publisher,
        &request.language,
        &request.template_id,
    )
    .map_err(|error| error.to_string())?;
    let payload = project.payload(render::available_fonts());
    *state.lock()? = Some(project);
    Ok(payload)
}

#[tauri::command]
pub fn open_project(state: State<'_, AppState>, path: String) -> Result<ProjectPayload, String> {
    let mut target = PathBuf::from(path.trim());
    if target.is_file() {
        if let Some(parent) = target.parent() {
            target = parent.to_path_buf();
        }
    }
    let project = Project::load(&target).map_err(|error| error.to_string())?;
    let payload = project.payload(render::available_fonts());
    *state.lock()? = Some(project);
    Ok(payload)
}

#[tauri::command]
pub fn close_project(state: State<'_, AppState>) -> Result<(), String> {
    *state.lock()? = None;
    Ok(())
}

/// Entrada de la estantería de inicio: el resumen o el error legible.
#[derive(Debug, Serialize)]
pub struct ProjectSummaryEntry {
    pub path: String,
    pub summary: Option<ProjectSummary>,
    pub error: Option<String>,
}

/// Resume varios libros para la pantalla de inicio sin abrirlos en la sesión.
///
/// Se ejecuta en un hilo bloqueante para no congelar la ventana mientras lee
/// metadatos y capítulos de cada carpeta.
#[tauri::command]
pub async fn project_summaries(paths: Vec<String>) -> Result<Vec<ProjectSummaryEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|path| match Project::summarize(&path) {
                Ok(summary) => ProjectSummaryEntry {
                    path,
                    summary: Some(summary),
                    error: None,
                },
                Err(error) => ProjectSummaryEntry {
                    path,
                    summary: None,
                    error: Some(error.to_string()),
                },
            })
            .collect()
    })
    .await
    .map_err(|error| format!("No se pudieron cargar los libros recientes: {error}"))
}

#[tauri::command]
pub fn save_meta(state: State<'_, AppState>, meta: ProjectFile) -> Result<ProjectFile, String> {
    state.with_project(|project| {
        project.save_meta(meta)?;
        Ok(project.meta.clone())
    })
}

#[tauri::command]
pub fn save_document(
    state: State<'_, AppState>,
    request: SaveDocumentRequest,
) -> Result<String, String> {
    let SaveDocumentRequest { id, document } = request;
    state.with_project(|project| {
        project.save_document(&id, document)?;
        Ok(project.meta.project.updated_at.clone())
    })
}

#[tauri::command]
pub fn add_node(
    state: State<'_, AppState>,
    request: AddNodeRequest,
) -> Result<NodeAdded, String> {
    state.with_project(|project| {
        let id = project.add_node(request.parent.as_deref(), request.kind, request.title)?;
        Ok(NodeAdded {
            id,
            outline: project.outline.clone(),
        })
    })
}

#[tauri::command]
pub fn rename_node(
    state: State<'_, AppState>,
    id: String,
    title: String,
) -> Result<Outline, String> {
    state.with_project(|project| {
        project.rename_node(&id, title)?;
        Ok(project.outline.clone())
    })
}

#[tauri::command]
pub fn set_notes(
    state: State<'_, AppState>,
    id: String,
    notes: String,
) -> Result<Outline, String> {
    state.with_project(|project| {
        project.set_notes(&id, notes)?;
        Ok(project.outline.clone())
    })
}

#[tauri::command]
pub fn set_include(
    state: State<'_, AppState>,
    id: String,
    include: bool,
) -> Result<Outline, String> {
    state.with_project(|project| {
        project.set_include(&id, include)?;
        Ok(project.outline.clone())
    })
}

/// Elimina un nodo y su descendencia. Devuelve los ids de documento borrados
/// para que la interfaz pueda limpiar su copia en memoria.
#[tauri::command]
pub fn delete_node(state: State<'_, AppState>, id: String) -> Result<Vec<String>, String> {
    state.with_project(|project| {
        let node = project
            .outline
            .find(&id)
            .ok_or_else(|| signatura_core::CoreError::NotFound(format!("elemento {id}")))?;
        let mut removed_docs = Vec::new();
        fn collect(node: &OutlineNode, out: &mut Vec<String>) {
            if node.kind.has_document() {
                out.push(node.id.clone());
            }
            for child in &node.children {
                collect(child, out);
            }
        }
        collect(node, &mut removed_docs);
        let stored = project.delete_node(&id)?;
        // `stored` contiene los ids con documento que existían en el árbol;
        // usamos nuestro recorrido previo para incluir también documentos
        // ausentes en disco.
        let _ = stored;
        Ok(removed_docs)
    })
}

#[tauri::command]
pub fn move_node(
    state: State<'_, AppState>,
    request: MoveNodeRequest,
) -> Result<Outline, String> {
    state.with_project(|project| {
        project.move_node(&request.id, request.parent.as_deref(), request.index)?;
        Ok(project.outline.clone())
    })
}

/// Crea una instantánea manual de todo el libro en `.history/snapshots/`.
#[tauri::command]
pub fn create_backup(
    state: State<'_, AppState>,
    label: Option<String>,
) -> Result<String, String> {
    state.with_project(|project| {
        let path = project.create_snapshot(label.as_deref())?;
        Ok(path.to_string_lossy().to_string())
    })
}

// ---------------------------------------------------------------------------
// Imágenes y assets
// ---------------------------------------------------------------------------

/// Importa una imagen elegida con el selector de archivos (ruta local).
#[tauri::command]
pub fn import_image_path(
    state: State<'_, AppState>,
    path: String,
) -> Result<ImportedAsset, String> {
    let source = PathBuf::from(path.trim());
    if path.trim().is_empty() {
        return Err("Indica el archivo de imagen.".to_string());
    }
    state
        .with_project(|project| project.import_asset_path(&source))
        .map_err(|error| error.to_string())
}

/// Importa una imagen recibida como base64 (arrastre o portapapeles).
#[tauri::command]
pub fn import_image_base64(
    state: State<'_, AppState>,
    name: String,
    data: String,
) -> Result<ImportedAsset, String> {
    if data.trim().is_empty() {
        return Err("Los datos de la imagen están vacíos.".to_string());
    }
    let fallback = if name.trim().is_empty() {
        "imagen".to_string()
    } else {
        name.trim().to_string()
    };
    state
        .with_project(|project| project.import_asset_base64(&fallback, &data))
        .map_err(|error| error.to_string())
}

/// Devuelve una imagen de `assets/` como data URL para el editor.
#[tauri::command]
pub fn read_asset(state: State<'_, AppState>, path: String) -> Result<String, String> {
    state
        .with_project(|project| project.asset_data_url(&path))
        .map_err(|error| error.to_string())
}

// ---------------------------------------------------------------------------
// Investigación y fichas
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateResearchRequest {
    pub kind: ResearchKind,
    #[serde(default)]
    pub title: String,
}

/// Crea una ficha de investigación y devuelve la ficha creada.
#[tauri::command]
pub fn create_research_card(
    state: State<'_, AppState>,
    request: CreateResearchRequest,
) -> Result<ResearchCard, String> {
    state
        .with_project(|project| project.add_research_card(request.kind, request.title))
        .map_err(|error| error.to_string())
}

/// Guarda (crea o actualiza) una ficha y devuelve la lista completa.
#[tauri::command]
pub fn save_research_card(
    state: State<'_, AppState>,
    card: ResearchCard,
) -> Result<Vec<ResearchCard>, String> {
    state
        .with_project(|project| {
            project.save_research_card(card)?;
            Ok(project.research.clone())
        })
        .map_err(|error| error.to_string())
}

/// Elimina una ficha y devuelve la lista completa.
#[tauri::command]
pub fn delete_research_card(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<ResearchCard>, String> {
    state
        .with_project(|project| {
            project.delete_research_card(&id)?;
            Ok(project.research.clone())
        })
        .map_err(|error| error.to_string())
}

// ---------------------------------------------------------------------------
// Bibliografía y referencias
// ---------------------------------------------------------------------------

/// Guarda (crea o actualiza) una fuente y devuelve la biblioteca completa.
#[tauri::command]
pub fn save_reference(
    state: State<'_, AppState>,
    reference: Reference,
) -> Result<Vec<Reference>, String> {
    state
        .with_project(|project| {
            project.save_reference(reference)?;
            Ok(project.references.clone())
        })
        .map_err(|error| error.to_string())
}

/// Elimina una fuente y devuelve la biblioteca completa.
#[tauri::command]
pub fn delete_reference(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<Reference>, String> {
    state
        .with_project(|project| {
            project.delete_reference(&id)?;
            Ok(project.references.clone())
        })
        .map_err(|error| error.to_string())
}

/// Importa un texto BibTeX y devuelve la biblioteca completa.
#[tauri::command]
pub fn import_bibtex(
    state: State<'_, AppState>,
    text: String,
) -> Result<Vec<Reference>, String> {
    if text.trim().is_empty() {
        return Err("El archivo BibTeX está vacío.".to_string());
    }
    state
        .with_project(|project| {
            project.import_bibtex(&text)?;
            Ok(project.references.clone())
        })
        .map_err(|error| error.to_string())
}

/// Exporta toda la biblioteca como texto BibTeX.
#[tauri::command]
pub fn export_bibtex(state: State<'_, AppState>) -> Result<String, String> {
    let project = state.snapshot()?;
    Ok(project.export_bibtex())
}

/// Lee un archivo `.bib` del disco e importa sus fuentes.
#[tauri::command]
pub fn import_bibtex_path(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<Reference>, String> {
    let source = PathBuf::from(path.trim());
    if path.trim().is_empty() {
        return Err("Indica el archivo BibTeX.".to_string());
    }
    if !source.is_file() {
        return Err("El archivo BibTeX no existe.".to_string());
    }
    let text = std::fs::read_to_string(&source)
        .map_err(|error| format!("No se pudo leer el archivo: {error}"))?;
    state
        .with_project(|project| {
            project.import_bibtex(&text)?;
            Ok(project.references.clone())
        })
        .map_err(|error| error.to_string())
}

/// Escribe la biblioteca exportada como BibTeX en la ruta indicada.
#[tauri::command]
pub fn save_bibtex(state: State<'_, AppState>, path: String) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err("Indica dónde guardar el archivo BibTeX.".to_string());
    }
    let project = state.snapshot()?;
    let text = project.export_bibtex();
    let mut target = PathBuf::from(path.trim());
    if target.extension().is_none() {
        target.set_extension("bib");
    }
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("No se pudo crear la carpeta destino: {error}"))?;
        }
    }
    atomic_write(&target, text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

// ---------------------------------------------------------------------------
// Portada
// ---------------------------------------------------------------------------

/// Exporta sólo la portada a PDF en la ruta indicada.
#[tauri::command]
pub fn export_cover_pdf(state: State<'_, AppState>, path: String) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err("Indica dónde guardar la portada.".to_string());
    }
    let project = state.snapshot()?;
    let mut target = PathBuf::from(path.trim());
    if target.extension().is_none() {
        target.set_extension("pdf");
    }
    let output = render::export_cover_pdf(&project.meta, &project.root)
        .map_err(|error| error.to_string())?;
    ensure_parent_dir(&target)?;
    atomic_write(&target, &output.bytes).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

/// Rasteriza la portada a PNG en la ruta indicada.
#[tauri::command]
pub fn export_cover_png(
    state: State<'_, AppState>,
    path: String,
    scale: Option<f32>,
) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err("Indica dónde guardar la portada.".to_string());
    }
    let project = state.snapshot()?;
    let mut target = PathBuf::from(path.trim());
    if target.extension().is_none() {
        target.set_extension("png");
    }
    let bytes = render::export_cover_png(&project.meta, &project.root, scale.unwrap_or(2.0))
        .map_err(|error| error.to_string())?;
    ensure_parent_dir(&target)?;
    atomic_write(&target, &bytes).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

// ---------------------------------------------------------------------------
// Exportación a Markdown y HTML
// ---------------------------------------------------------------------------

/// Exporta el libro a Markdown.
#[tauri::command]
pub fn export_markdown(state: State<'_, AppState>, path: String) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err("Indica dónde guardar el Markdown.".to_string());
    }
    let project = state.snapshot()?;
    export::ensure_exportable(&project.outline).map_err(|error| error.to_string())?;
    let text = export::export_markdown(
        &project.meta,
        &project.outline,
        &project.documents,
        &project.references,
    )
    .map_err(|error| error.to_string())?;
    let mut target = PathBuf::from(path.trim());
    if target.extension().is_none() {
        target.set_extension("md");
    }
    ensure_parent_dir(&target)?;
    atomic_write(&target, text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

/// Exporta el libro a HTML autocontenido.
#[tauri::command]
pub fn export_html(state: State<'_, AppState>, path: String) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err("Indica dónde guardar el HTML.".to_string());
    }
    let project = state.snapshot()?;
    export::ensure_exportable(&project.outline).map_err(|error| error.to_string())?;
    let text = export::export_html(
        &project.meta,
        &project.outline,
        &project.documents,
        &project.references,
    )
    .map_err(|error| error.to_string())?;
    let mut target = PathBuf::from(path.trim());
    if target.extension().is_none() {
        target.set_extension("html");
    }
    ensure_parent_dir(&target)?;
    atomic_write(&target, text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

/// Exporta el libro a EPUB 3.
#[tauri::command]
pub fn export_epub(state: State<'_, AppState>, path: String) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err("Indica dónde guardar el EPUB.".to_string());
    }
    let project = state.snapshot()?;
    export::ensure_exportable(&project.outline).map_err(|error| error.to_string())?;
    let bytes = export::export_epub(
        &project.meta,
        &project.outline,
        &project.documents,
        &project.references,
    )
    .map_err(|error| error.to_string())?;
    let mut target = PathBuf::from(path.trim());
    if target.extension().is_none() {
        target.set_extension("epub");
    }
    ensure_parent_dir(&target)?;
    atomic_write(&target, &bytes).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

/// Exporta el libro a DOCX editable.
#[tauri::command]
pub fn export_docx(state: State<'_, AppState>, path: String) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err("Indica dónde guardar el DOCX.".to_string());
    }
    let project = state.snapshot()?;
    export::ensure_exportable(&project.outline).map_err(|error| error.to_string())?;
    let bytes = docx::export_docx(
        &project.meta,
        &project.outline,
        &project.documents,
        &project.references,
        &project.root,
    )
    .map_err(|error| error.to_string())?;
    let mut target = PathBuf::from(path.trim());
    if target.extension().is_none() {
        target.set_extension("docx");
    }
    ensure_parent_dir(&target)?;
    atomic_write(&target, &bytes).map_err(|error| error.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

// ---------------------------------------------------------------------------
// Composición y exportación
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn compile_preview(
    state: State<'_, AppState>,
    scale: Option<f32>,
) -> Result<render::PreviewResult, String> {
    let project = state.snapshot()?;
    let scale = scale.unwrap_or(1.35);
    tauri::async_runtime::spawn_blocking(move || {
        render::preview_book(
            &project.meta,
            &project.outline,
            &project.documents,
            &project.references,
            &project.root,
            scale,
            12,
        )
        .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| format!("La composición se interrumpió: {error}"))?
}

#[tauri::command]
pub async fn export_pdf(
    state: State<'_, AppState>,
    request: ExportRequest,
) -> Result<ExportOutcome, String> {
    let project = state.snapshot()?;
    let mut path = PathBuf::from(request.path.trim());
    if request.path.trim().is_empty() {
        return Err("Indica dónde guardar el PDF.".to_string());
    }
    if path.extension().is_none() {
        path.set_extension("pdf");
    }
    ensure_parent_dir(&path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let started = Instant::now();
        let output = render::export_pdf(
            &project.meta,
            &project.outline,
            &project.documents,
            &project.references,
            &project.root,
        )
        .map_err(|error| error.to_string())?;
        atomic_write(&path, &output.bytes).map_err(|error| error.to_string())?;
        Ok(ExportOutcome {
            path: path.to_string_lossy().to_string(),
            pages: output.page_count,
            bytes: output.bytes.len(),
            warnings: output.warnings,
            compile_ms: started.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|error| format!("La exportación se interrumpió: {error}"))?
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("No se pudo crear la carpeta destino: {error}"))?;
        }
    }
    Ok(())
}
