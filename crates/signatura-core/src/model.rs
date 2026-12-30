//! Modelo de datos persistido en `signatura.toml`, `outline.json` y `chapters/`.
//!
//! Los documentos se guardan como JSON de ProseMirror (el formato nativo de
//! TipTap). Así el editor web y el compilador Typst trabajan sobre la misma
//! estructura sin conversiones lossy.

use crate::citations::CitationsConfig;
use crate::references::Reference;
use crate::research::ResearchCard;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Documento ProseMirror
// ---------------------------------------------------------------------------

/// Documento enriquecido con la forma exacta de ProseMirror/TipTap.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProseDoc {
    #[serde(rename = "type", default = "doc_type")]
    pub node_type: String,
    #[serde(default)]
    pub content: Vec<ProseNode>,
}

fn doc_type() -> String {
    "doc".to_string()
}

impl Default for ProseDoc {
    fn default() -> Self {
        Self::empty()
    }
}

impl ProseDoc {
    pub fn empty() -> Self {
        Self {
            node_type: doc_type(),
            content: vec![ProseNode {
                node_type: "paragraph".to_string(),
                ..Default::default()
            }],
        }
    }

    /// Texto plano del documento, separando bloques con saltos de línea.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        collect_plain(&self.content, &mut out);
        out
    }

    /// Estadísticas ligeras para el editor y el inspector.
    pub fn stats(&self) -> DocStats {
        let mut stats = DocStats::default();
        collect_stats(&self.content, &mut stats);
        stats.reading_minutes = if stats.words == 0 {
            0
        } else {
            ((stats.words as f64) / 220.0).ceil() as u32
        };
        stats
    }

    /// Cambia el título del documento si existe un nodo de encabezado inicial.
    /// No se usa para el título del capítulo (ese vive en el árbol), pero deja
    /// la puerta abierta a futuras herramientas de importación.
    pub fn is_empty(&self) -> bool {
        self.content.iter().all(|node| match node.node_type.as_str() {
            "paragraph" | "heading" => node
                .content
                .iter()
                .all(|child| child.text.as_deref().unwrap_or("").trim().is_empty()),
            _ => false,
        })
    }
}

fn collect_plain(nodes: &[ProseNode], out: &mut String) {
    for node in nodes {
        if let Some(text) = &node.text {
            out.push_str(text);
        }
        if !node.content.is_empty() {
            collect_plain(&node.content, out);
        }
        if matches!(
            node.node_type.as_str(),
            "paragraph" | "heading" | "codeBlock" | "blockquote" | "listItem" | "tableRow"
        ) {
            out.push('\n');
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProseNode {
    #[serde(rename = "type")]
    pub node_type: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub attrs: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<ProseNode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ProseMark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Default for ProseNode {
    fn default() -> Self {
        Self {
            node_type: String::new(),
            attrs: Map::new(),
            content: Vec::new(),
            marks: Vec::new(),
            text: None,
        }
    }
}

impl ProseNode {
    pub fn paragraph(text: impl Into<String>) -> Self {
        Self {
            node_type: "paragraph".to_string(),
            content: vec![ProseNode {
                node_type: "text".to_string(),
                text: Some(text.into()),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    pub fn attr_str(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).and_then(Value::as_str)
    }

    pub fn attr_u64(&self, key: &str) -> Option<u64> {
        self.attrs.get(key).and_then(Value::as_u64)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProseMark {
    #[serde(rename = "type")]
    pub mark_type: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub attrs: Map<String, Value>,
}

impl ProseMark {
    pub fn attr_str(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).and_then(Value::as_str)
    }
}

/// Estadísticas de un documento o de una agregación de documentos.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocStats {
    pub words: u64,
    pub characters: u64,
    pub characters_no_spaces: u64,
    pub paragraphs: u64,
    pub reading_minutes: u32,
}

impl DocStats {
    pub fn add(&mut self, other: DocStats) {
        self.words += other.words;
        self.characters += other.characters;
        self.characters_no_spaces += other.characters_no_spaces;
        self.paragraphs += other.paragraphs;
        self.reading_minutes += other.reading_minutes;
    }
}

fn collect_stats(nodes: &[ProseNode], stats: &mut DocStats) {
    for node in nodes {
        if let Some(text) = &node.text {
            stats.words += text.split_whitespace().count() as u64;
            stats.characters += text.chars().count() as u64;
            stats.characters_no_spaces +=
                text.chars().filter(|c| !c.is_whitespace()).count() as u64;
        }
        if matches!(node.node_type.as_str(), "paragraph" | "heading") {
            stats.paragraphs += 1;
        }
        if !node.content.is_empty() {
            collect_stats(&node.content, stats);
        }
    }
}

// ---------------------------------------------------------------------------
// Árbol del libro
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Part,
    Chapter,
    Scene,
    Appendix,
    Cover,
    Copyright,
    Dedication,
    Epigraph,
    Preface,
    Toc,
}

impl NodeKind {
    pub const ALL: [NodeKind; 10] = [
        NodeKind::Part,
        NodeKind::Chapter,
        NodeKind::Scene,
        NodeKind::Appendix,
        NodeKind::Cover,
        NodeKind::Copyright,
        NodeKind::Dedication,
        NodeKind::Epigraph,
        NodeKind::Preface,
        NodeKind::Toc,
    ];

    /// Etiqueta corta para la interfaz.
    pub fn label(self) -> &'static str {
        match self {
            NodeKind::Part => "Parte",
            NodeKind::Chapter => "Capítulo",
            NodeKind::Scene => "Escena",
            NodeKind::Appendix => "Apéndice",
            NodeKind::Cover => "Portada",
            NodeKind::Copyright => "Créditos",
            NodeKind::Dedication => "Dedicatoria",
            NodeKind::Epigraph => "Epígrafe",
            NodeKind::Preface => "Prefacio",
            NodeKind::Toc => "Índice",
        }
    }

    /// Título por defecto al crear un nodo vacío.
    pub fn default_title(self) -> &'static str {
        match self {
            NodeKind::Scene => "",
            other => other.label(),
        }
    }

    /// Una parte sólo agrupa; no tiene documento propio.
    pub fn is_container(self) -> bool {
        matches!(self, NodeKind::Part)
    }

    /// La portada y el índice se generan a partir de los metadatos y el árbol.
    pub fn is_generated(self) -> bool {
        matches!(self, NodeKind::Cover | NodeKind::Toc)
    }

    /// Los nodos con documento enriquecido editable.
    pub fn has_document(self) -> bool {
        !self.is_container() && !self.is_generated()
    }

    pub fn is_front_matter(self) -> bool {
        matches!(
            self,
            NodeKind::Cover
                | NodeKind::Copyright
                | NodeKind::Dedication
                | NodeKind::Epigraph
                | NodeKind::Preface
                | NodeKind::Toc
        )
    }

    pub fn is_body(self) -> bool {
        matches!(
            self,
            NodeKind::Part | NodeKind::Chapter | NodeKind::Scene | NodeKind::Appendix
        )
    }

    /// Reglas de anidación del árbol (se validan también en el backend).
    pub fn allowed_under(self, parent: Option<NodeKind>) -> bool {
        match self {
            NodeKind::Part => parent.is_none(),
            NodeKind::Chapter => matches!(parent, None | Some(NodeKind::Part)),
            NodeKind::Scene => {
                matches!(parent, None | Some(NodeKind::Part) | Some(NodeKind::Chapter))
            }
            // Preliminares, índice y apéndices viven en la raíz.
            _ => parent.is_none(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OutlineNode {
    pub id: String,
    #[serde(default)]
    pub title: String,
    pub kind: NodeKind,
    #[serde(default)]
    pub children: Vec<OutlineNode>,
    /// Notas privadas de trabajo (sinopsis, avances); nunca se exportan.
    #[serde(default)]
    pub notes: String,
    /// Permite excluir un capítulo o una rama completa de la exportación.
    #[serde(default = "default_true")]
    pub include_in_export: bool,
}

fn default_true() -> bool {
    true
}

impl OutlineNode {
    pub fn new(kind: NodeKind, title: impl Into<String>) -> Self {
        let title = title.into();
        let title = if title.trim().is_empty() {
            kind.default_title().to_string()
        } else {
            title
        };
        Self {
            id: new_id(),
            title,
            kind,
            children: Vec::new(),
            notes: String::new(),
            include_in_export: true,
        }
    }

    /// Título visible en la interfaz (las escenas vacías muestran una pista).
    pub fn ui_title(&self) -> String {
        let trimmed = self.title.trim();
        if !trimmed.is_empty() {
            trimmed.to_string()
        } else if self.kind == NodeKind::Scene {
            "Escena sin título".to_string()
        } else {
            self.kind.label().to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Outline {
    #[serde(default = "outline_version")]
    pub version: u32,
    #[serde(default)]
    pub nodes: Vec<OutlineNode>,
}

fn outline_version() -> u32 {
    1
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            version: outline_version(),
            nodes: Vec::new(),
        }
    }
}

/// Identificador seguro para nombres de archivo (32 hex, sin guiones).
pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Comprueba que un id sólo contenga caracteres seguros antes de usarlo como
/// nombre de archivo. Evita cualquier intento de path traversal en proyectos
/// manipulados externamente.
pub fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

// ---------------------------------------------------------------------------
// Metadatos, diseño y tipografía
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BookMeta {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub publisher: String,
    pub year: i32,
    pub language: String,
    pub isbn: String,
    pub description: String,
}

impl Default for BookMeta {
    fn default() -> Self {
        Self {
            title: "Libro sin título".to_string(),
            subtitle: String::new(),
            author: "Autor".to_string(),
            publisher: String::new(),
            year: chrono::Local::now().format("%Y").to_string().parse().unwrap_or(2026),
            language: "es".to_string(),
            isbn: String::new(),
            description: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProjectInfo {
    pub schema_version: u32,
    pub id: String,
    pub template_id: String,
    pub created_at: String,
    pub updated_at: String,
    /// Ruta relativa del árbol dentro del proyecto.
    pub outline_file: String,
    /// Ruta relativa de la carpeta de capítulos.
    pub chapters_dir: String,
}

impl Default for ProjectInfo {
    fn default() -> Self {
        let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        Self {
            schema_version: 1,
            id: new_id(),
            template_id: "novela_clasica".to_string(),
            created_at: now.clone(),
            updated_at: now,
            outline_file: "outline.json".to_string(),
            chapters_dir: "chapters".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProjectFile {
    pub project: ProjectInfo,
    pub book: BookMeta,
    pub design: DesignConfig,
}

impl Default for ProjectFile {
    fn default() -> Self {
        Self {
            project: ProjectInfo::default(),
            book: BookMeta::default(),
            design: DesignConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PageSize {
    Letter,
    A4,
    A5,
    HalfLetter,
    Kdp5x8,
    Kdp5_25x8,
    Kdp5_5x8_5,
    Kdp6x9,
    Kdp7x10,
    Custom,
}

impl Default for PageSize {
    fn default() -> Self {
        Self::Kdp5_5x8_5
    }
}

impl PageSize {
    pub const ALL: [PageSize; 10] = [
        PageSize::Letter,
        PageSize::A4,
        PageSize::A5,
        PageSize::HalfLetter,
        PageSize::Kdp5x8,
        PageSize::Kdp5_25x8,
        PageSize::Kdp5_5x8_5,
        PageSize::Kdp6x9,
        PageSize::Kdp7x10,
        PageSize::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PageSize::Letter => "Carta (8,5 × 11 pulg.)",
            PageSize::A4 => "A4 (210 × 297 mm)",
            PageSize::A5 => "A5 (148 × 210 mm)",
            PageSize::HalfLetter => "Media carta (5,5 × 8,5 pulg.)",
            PageSize::Kdp5x8 => "KDP 5 × 8 pulg.",
            PageSize::Kdp5_25x8 => "KDP 5,25 × 8 pulg.",
            PageSize::Kdp5_5x8_5 => "KDP 5,5 × 8,5 pulg.",
            PageSize::Kdp6x9 => "KDP 6 × 9 pulg.",
            PageSize::Kdp7x10 => "KDP 7 × 10 pulg.",
            PageSize::Custom => "Personalizado",
        }
    }

    /// Dimensiones en milímetros (ancho, alto).
    pub fn dimensions_mm(self, custom_width: f64, custom_height: f64) -> (f64, f64) {
        match self {
            PageSize::Letter => (215.9, 279.4),
            PageSize::A4 => (210.0, 297.0),
            PageSize::A5 => (148.0, 210.0),
            PageSize::HalfLetter => (139.7, 215.9),
            PageSize::Kdp5x8 => (127.0, 203.2),
            PageSize::Kdp5_25x8 => (133.35, 203.2),
            PageSize::Kdp5_5x8_5 => (139.7, 215.9),
            PageSize::Kdp6x9 => (152.4, 228.6),
            PageSize::Kdp7x10 => (177.8, 254.0),
            PageSize::Custom => (
                custom_width.clamp(80.0, 500.0),
                custom_height.clamp(80.0, 500.0),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    Center,
}

impl Default for TextAlign {
    fn default() -> Self {
        Self::Center
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HeaderMode {
    Blank,
    BookTitle,
    ChapterTitle,
}

impl Default for HeaderMode {
    fn default() -> Self {
        Self::BookTitle
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CoverBackground {
    Paper,
    Ink,
    Oxblood,
    Forest,
    Slate,
}

impl Default for CoverBackground {
    fn default() -> Self {
        Self::Ink
    }
}

/// Alineación horizontal de una capa de portada.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CoverAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// Rol de una capa de portada. `Text` es texto libre; los demás se rellenan con
/// los datos del libro cuando `text` queda vacío.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CoverLayerRole {
    #[default]
    Text,
    Title,
    Subtitle,
    Author,
    Publisher,
    Year,
}

fn default_cover_y() -> f64 {
    50.0
}

fn default_cover_size() -> f64 {
    12.0
}

/// Una capa de texto de la portada, con posición y tipografía propias.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoverLayer {
    pub id: String,
    #[serde(default)]
    pub role: CoverLayerRole,
    /// Texto explícito; si está vacío y hay `role`, se toma del libro.
    #[serde(default)]
    pub text: String,
    /// Posición vertical como porcentaje de la altura de la página (0–100).
    #[serde(default = "default_cover_y")]
    pub y_percent: f64,
    #[serde(default)]
    pub align: CoverAlign,
    #[serde(default = "default_cover_size")]
    pub size_pt: f64,
    /// Fuente de la capa; vacía usa la fuente de títulos del libro.
    #[serde(default)]
    pub font: String,
    /// Color en hex (`#rrggbb`); vacío usa la tinta de la portada.
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PageConfig {
    pub size: PageSize,
    pub custom_width_mm: f64,
    pub custom_height_mm: f64,
    pub margin_top_mm: f64,
    pub margin_bottom_mm: f64,
    /// Margen interior (lado del lomo). En páginas simétricas se alterna.
    pub margin_inside_mm: f64,
    /// Margen exterior.
    pub margin_outside_mm: f64,
    /// Espacio extra reservado al lomo en impresión.
    pub gutter_mm: f64,
    pub mirror_margins: bool,
}

impl Default for PageConfig {
    fn default() -> Self {
        Self {
            size: PageSize::Kdp5_5x8_5,
            custom_width_mm: 152.4,
            custom_height_mm: 228.6,
            margin_top_mm: 20.0,
            margin_bottom_mm: 22.0,
            margin_inside_mm: 18.0,
            margin_outside_mm: 15.0,
            gutter_mm: 3.0,
            mirror_margins: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TypographyConfig {
    pub body_font: String,
    pub heading_font: String,
    pub mono_font: String,
    pub body_size_pt: f64,
    /// Interlineado como múltiplo del cuerpo (1,5 = 150 %).
    pub line_height: f64,
    pub paragraph_spacing_em: f64,
    pub first_line_indent_em: f64,
    pub justify: bool,
    pub hyphenate: bool,
    pub chapter_title_align: TextAlign,
}

impl Default for TypographyConfig {
    fn default() -> Self {
        Self {
            body_font: "EB Garamond".to_string(),
            heading_font: "EB Garamond".to_string(),
            mono_font: "JetBrains Mono".to_string(),
            body_size_pt: 11.5,
            line_height: 1.5,
            paragraph_spacing_em: 0.0,
            first_line_indent_em: 1.5,
            justify: true,
            hyphenate: true,
            chapter_title_align: TextAlign::Center,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HeaderFooterConfig {
    pub show_header: bool,
    pub even_header: HeaderMode,
    pub odd_header: HeaderMode,
    pub show_page_number: bool,
    /// Numera portadilla, créditos, índice, etc. con romanos.
    pub roman_preliminaries: bool,
    /// Reinicia a 1 la numeración al comenzar el cuerpo.
    pub restart_page_at_body: bool,
    /// Oculta el folio en la primera página de cada capítulo.
    pub hide_chapter_first_page: bool,
}

impl Default for HeaderFooterConfig {
    fn default() -> Self {
        Self {
            show_header: true,
            even_header: HeaderMode::BookTitle,
            odd_header: HeaderMode::ChapterTitle,
            show_page_number: true,
            roman_preliminaries: true,
            restart_page_at_body: true,
            hide_chapter_first_page: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct CoverConfig {
    /// Fondo sólido editorial.
    pub background: CoverBackground,
    /// Imagen de fondo (ruta relativa en `assets/`); vacía usa el color sólido.
    #[serde(default)]
    pub background_image: String,
    /// Capas de texto personalizadas. Si están vacías, la portada usa la
    /// composición editorial clásica generada a partir de los datos del libro.
    #[serde(default)]
    pub layers: Vec<CoverLayer>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct DesignConfig {
    pub page: PageConfig,
    pub typography: TypographyConfig,
    pub header_footer: HeaderFooterConfig,
    pub cover: CoverConfig,
    /// Estilo de citación y bibliografía del libro.
    #[serde(default)]
    pub citations: CitationsConfig,
}

/// Documento persistido en `chapters/{id}.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StoredDocument {
    pub version: u32,
    pub id: String,
    pub updated_at: String,
    pub document: ProseDoc,
}

impl StoredDocument {
    pub fn new(id: impl Into<String>, document: ProseDoc) -> Self {
        Self {
            version: 1,
            id: id.into(),
            updated_at: now_iso(),
            document,
        }
    }
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// Resultado de importar una imagen al `assets/` del libro.
///
/// `path` es la ruta relativa portable (por ejemplo `assets/caption-1a2b3c.png`)
/// que se guarda en los documentos y se resuelve al componer con Typst.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportedAsset {
    pub path: String,
    pub name: String,
    pub bytes: usize,
}

/// Metadatos públicos de una plantilla para el selector visual.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TemplateInfo {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    /// Colores de la miniatura (hex): papel, tinta y acento.
    pub swatch_paper: String,
    pub swatch_ink: String,
    pub swatch_accent: String,
    pub serif: bool,
    pub page_size_label: String,
    pub body_font: String,
}

// ---------------------------------------------------------------------------
// Carga completa del proyecto para la interfaz
// ---------------------------------------------------------------------------

/// Proyecto abierto: metadatos + árbol + documentos + fichas + fuentes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectPayload {
    pub root: String,
    pub folder_name: String,
    pub meta: ProjectFile,
    pub outline: Outline,
    pub documents: HashMap<String, ProseDoc>,
    /// Fichas de investigación (personajes, lugares, líneas de tiempo, notas).
    pub research: Vec<ResearchCard>,
    /// Fuentes bibliográficas de la biblioteca (`refs/`).
    pub references: Vec<Reference>,
    pub fonts: Vec<String>,
}

/// Resumen ligero de un libro para la estantería de la pantalla de inicio.
///
/// Se calcula sin abrir el proyecto en la sesión activa y sin cargar fichas ni
/// bibliografía: sólo metadatos, árbol, portada y el texto de los capítulos.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProjectSummary {
    pub root: String,
    pub folder_name: String,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub publisher: String,
    pub year: i32,
    pub template_id: String,
    /// Fecha ISO de la última edición conocida (metadatos o capítulos).
    pub updated_at: String,
    pub words: u64,
    pub chapters: usize,
    pub scenes: usize,
    /// Primeras palabras del cuerpo del libro, para la vista previa.
    pub excerpt: String,
    pub cover_background: CoverBackground,
    pub cover_background_image: String,
    /// Imagen de fondo ya codificada como data URL para la vista previa.
    pub cover_image: String,
    pub cover_layers: Vec<CoverLayer>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_referencias_de_nota_sobreviven_al_json() {
        let original = r#"{
            "type": "doc",
            "content": [{
                "type": "paragraph",
                "content": [
                    {"type": "text", "text": "Hola"},
                    {"type": "noteReference", "attrs": {"id": "n1", "kind": "footnote", "body": "Una nota al pie"}},
                    {"type": "noteReference", "attrs": {"id": "n2", "kind": "endnote", "body": "Una nota final"}}
                ]
            }]
        }"#;
        let doc: ProseDoc = serde_json::from_str(original).unwrap();
        let paragraph = &doc.content[0];
        assert_eq!(paragraph.content[1].node_type, "noteReference");
        assert_eq!(paragraph.content[1].attr_str("kind"), Some("footnote"));
        assert_eq!(
            paragraph.content[1].attr_str("body"),
            Some("Una nota al pie")
        );
        assert_eq!(paragraph.content[2].attr_str("kind"), Some("endnote"));
        assert_eq!(
            paragraph.content[2].attr_str("body"),
            Some("Una nota final")
        );

        // Ida y vuelta sin pérdida de atributos ni del orden del documento.
        let json = serde_json::to_string(&doc).unwrap();
        let roundtrip: ProseDoc = serde_json::from_str(&json).unwrap();
        assert_eq!(doc, roundtrip);

        // Las notas no contaminan el manuscrito ni sus estadísticas.
        assert_eq!(doc.plain_text().trim(), "Hola");
        assert_eq!(doc.stats().words, 1);
        // Un documento con solo una nota tampoco es texto escrito.
        let solo_nota = ProseDoc {
            node_type: "doc".to_string(),
            content: vec![ProseNode {
                node_type: "paragraph".to_string(),
                content: vec![ProseNode {
                    node_type: "noteReference".to_string(),
                    attrs: paragraph.content[1].attrs.clone(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
        };
        assert!(solo_nota.is_empty());
    }
}
