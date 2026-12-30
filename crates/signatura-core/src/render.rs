//! Motor de composición: convierte el libro en código Typst, compila el
//! documento paginado y exporta PDF o páginas raster para la vista previa.
//!
//! Typst se ejecuta **embebido** (no se necesita instalar ninguna CLI). Las
//! fuentes editoriales libres viajan dentro del binario y, además, se
//! descubren las fuentes instaladas en el sistema operativo.

use crate::citations::{bibliography_entry, in_text_citation, CitationStyle};
use crate::error::{CoreError, Result};
use crate::model::*;
use crate::references::Reference;
use base64::Engine;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;
use typst::diag::{FileError, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{DiagSpanKind, FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::Font;
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::{self, FontStore};
use typst_layout::PagedDocument;
use typst_render::RenderOptions;

// Fuentes variables editoriales incluidas en el binario (licencia SIL OFL,
// textos de licencia en `fonts/OFL-*.txt`).
const EDITORIAL_FONTS: &[&[u8]] = &[
    include_bytes!("../fonts/EBGaramond-Variable.ttf"),
    include_bytes!("../fonts/EBGaramond-Italic-Variable.ttf"),
    include_bytes!("../fonts/SourceSerif4-Variable.ttf"),
    include_bytes!("../fonts/SourceSerif4-Italic-Variable.ttf"),
    include_bytes!("../fonts/Inter-Variable.ttf"),
    include_bytes!("../fonts/Inter-Italic-Variable.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Variable.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Italic-Variable.ttf"),
];

struct Assets {
    library: LazyHash<Library>,
    fonts: FontStore,
}

static ASSETS: OnceLock<Assets> = OnceLock::new();

fn assets() -> &'static Assets {
    ASSETS.get_or_init(|| {
        let mut store = FontStore::new();
        // 1) Fuentes base de Typst (Libertinus, New Computer Modern, DejaVu Mono).
        store.extend(fonts::embedded());
        // 2) Fuentes editoriales incluidas en Signatura.
        for data in EDITORIAL_FONTS {
            for font in Font::iter(Bytes::new(*data)) {
                let info = font.info().clone();
                store.push((font, info));
            }
        }
        // 3) Fuentes instaladas en el sistema operativo.
        store.extend(fonts::system());
        Assets {
            library: LazyHash::new(Library::builder().build()),
            fonts: store,
        }
    })
}

/// Lista ordenada de familias tipográficas disponibles para componer.
pub fn available_fonts() -> Vec<String> {
    let assets = assets();
    let mut names: Vec<String> = assets
        .fonts
        .book()
        .families()
        .map(|(name, _)| name.to_string())
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names
}

fn has_font(name: &str) -> bool {
    assets()
        .fonts
        .book()
        .families()
        .any(|(family, _)| family.eq_ignore_ascii_case(name))
}

fn resolve_font(desired: &str, fallback: &str, warnings: &mut Vec<String>) -> String {
    if has_font(desired) {
        return desired.to_string();
    }
    warnings.push(format!(
        "La fuente «{desired}» no está instalada; se usará «{fallback}»."
    ));
    fallback.to_string()
}

// ---------------------------------------------------------------------------
// Mundo Typst
// ---------------------------------------------------------------------------

struct BookWorld {
    main: FileId,
    source: Source,
    today: Option<Datetime>,
    /// Raíz del proyecto para resolver rutas relativas de `assets/`.
    root: PathBuf,
}

impl BookWorld {
    fn new(source_text: String, root: PathBuf) -> Result<Self> {
        let path = VirtualPath::new("main.typ").expect("la ruta de entrada Typst es válida");
        let main = RootedPath::new(VirtualRoot::Project, path).intern();
        let source = Source::new(main, source_text);
        let now = chrono::Local::now();
        let today = Datetime::from_ymd(
            chrono::Datelike::year(&now),
            chrono::Datelike::month(&now) as u8,
            chrono::Datelike::day(&now) as u8,
        );
        Ok(Self {
            main,
            source,
            today,
            root,
        })
    }

    fn missing(id: FileId) -> FileError {
        FileError::NotFound(id.vpath().get_without_slash().into())
    }

    /// Resuelve un `FileId` secundario (imágenes de `assets/`) contra la raíz
    /// del proyecto. Rechaza cualquier ruta que intente salir de la carpeta.
    fn asset_bytes(&self, id: FileId) -> Option<Bytes> {
        let rel = id.vpath().get_without_slash();
        if rel.is_empty() || rel.contains("..") {
            return None;
        }
        let candidate = self.root.join(rel);
        std::fs::read(&candidate).ok().map(Bytes::new)
    }
}

impl World for BookWorld {
    fn library(&self) -> &LazyHash<Library> {
        &assets().library
    }

    fn book(&self) -> &LazyHash<typst::text::FontBook> {
        assets().fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> std::result::Result<Source, FileError> {
        if id == self.main {
            Ok(self.source.clone())
        } else {
            Err(Self::missing(id))
        }
    }

    fn file(&self, id: FileId) -> std::result::Result<Bytes, FileError> {
        if id == self.main {
            Ok(Bytes::from_string(self.source.text().to_string()))
        } else if let Some(bytes) = self.asset_bytes(id) {
            Ok(bytes)
        } else {
            Err(Self::missing(id))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        assets().fonts.font(index)
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        self.today
    }
}

// ---------------------------------------------------------------------------
// API pública de composición
// ---------------------------------------------------------------------------

pub struct CompiledBook {
    pub document: PagedDocument,
    pub warnings: Vec<String>,
    /// Código Typst generado; útil para depurar y para las pruebas.
    pub typst_source: String,
}

pub struct PdfOutput {
    pub bytes: Vec<u8>,
    pub page_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PreviewPage {
    pub number: usize,
    pub data_url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PreviewResult {
    pub pages: Vec<PreviewPage>,
    pub total_pages: usize,
    pub truncated: bool,
    pub warnings: Vec<String>,
    pub compile_ms: u64,
}

/// Compila el libro a un documento paginado de Typst. `root` es la carpeta del
/// proyecto; permite resolver las imágenes relativas de `assets/`. `references`
/// es la biblioteca para citar y componer la bibliografía.
pub fn compile_book(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
    root: &Path,
) -> Result<CompiledBook> {
    let (source, mut font_warnings) = generate_typst(meta, outline, documents, references)?;
    let world = BookWorld::new(source.clone(), root.to_path_buf())?;
    let warned = typst::compile::<PagedDocument>(&world);
    let mut warnings = font_warnings.drain(..).collect::<Vec<_>>();
    for warning in &warned.warnings {
        warnings.push(format_diagnostic(warning, &world));
    }
    match warned.output {
        Ok(document) => Ok(CompiledBook {
            document,
            warnings,
            typst_source: source,
        }),
        Err(errors) => {
            let message = errors
                .iter()
                .map(|error| format_diagnostic(error, &world))
                .collect::<Vec<_>>()
                .join("\n");
            Err(CoreError::TypstCompile(message))
        }
    }
}

/// Exporta el libro completo a PDF con marcadores de navegación.
pub fn export_pdf(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
    root: &Path,
) -> Result<PdfOutput> {
    let compiled = compile_book(meta, outline, documents, references, root)?;
    let options = typst_pdf::PdfOptions {
        creator: typst::foundations::Smart::Custom(Some("Signatura".to_string())),
        ..typst_pdf::PdfOptions::default()
    };
    let bytes = typst_pdf::pdf(&compiled.document, &options).map_err(|errors| {
        let message = errors
            .iter()
            .map(|error| error.message.to_string())
            .collect::<Vec<_>>()
            .join("; ");
        CoreError::Pdf(message)
    })?;
    Ok(PdfOutput {
        bytes,
        page_count: compiled.document.pages().len(),
        warnings: compiled.warnings,
    })
}

/// Compone el libro y rasteriza las primeras `max_pages` páginas para la
/// vista previa del inspector.
pub fn preview_book(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
    root: &Path,
    pixel_per_pt: f32,
    max_pages: usize,
) -> Result<PreviewResult> {
    let started = Instant::now();
    let compiled = compile_book(meta, outline, documents, references, root)?;
    let scale = pixel_per_pt.clamp(0.7, 2.5);
    let total_pages = compiled.document.pages().len();
    let limit = max_pages.clamp(1, 200);
    let mut pages = Vec::with_capacity(total_pages.min(limit));
    let options = RenderOptions {
        pixel_per_pt: typst::utils::Scalar::new(scale as f64),
        render_bleed: false,
    };
    for (index, page) in compiled.document.pages().iter().take(limit).enumerate() {
        let pixmap = typst_render::render(page, &options);
        let png = pixmap
            .encode_png()
            .map_err(|e| CoreError::Render(e.to_string()))?;
        let data_url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        );
        pages.push(PreviewPage {
            number: index + 1,
            data_url,
            width: pixmap.width(),
            height: pixmap.height(),
        });
    }
    Ok(PreviewResult {
        pages,
        total_pages,
        truncated: total_pages > limit,
        warnings: compiled.warnings,
        compile_ms: started.elapsed().as_millis() as u64,
    })
}

/// Genera el código Typst de sólo la portada (preámbulo + página de portada).
fn cover_document(meta: &ProjectFile) -> Result<(String, Vec<String>)> {
    let mut warnings = Vec::new();
    let typo = &meta.design.typography;
    let body_font = resolve_font(&typo.body_font, "Libertinus Serif", &mut warnings);
    let heading_font = resolve_font(&typo.heading_font, "Libertinus Serif", &mut warnings);
    let mono_font = resolve_font(&typo.mono_font, "DejaVu Sans Mono", &mut warnings);
    let mut source = preamble(meta, &body_font, &heading_font, &mono_font);
    source.push_str(&cover_page(&meta.design, &meta.book, &body_font, &heading_font));
    Ok((source, warnings))
}

fn compile_cover(meta: &ProjectFile, root: &Path) -> Result<(PagedDocument, Vec<String>)> {
    let (source, mut warnings) = cover_document(meta)?;
    let world = BookWorld::new(source, root.to_path_buf())?;
    let warned = typst::compile::<PagedDocument>(&world);
    for warning in &warned.warnings {
        warnings.push(format_diagnostic(warning, &world));
    }
    let document = warned.output.map_err(|errors| {
        let message = errors
            .iter()
            .map(|error| format_diagnostic(error, &world))
            .collect::<Vec<_>>()
            .join("\n");
        CoreError::TypstCompile(message)
    })?;
    Ok((document, warnings))
}

/// Exporta sólo la portada a PDF.
pub fn export_cover_pdf(meta: &ProjectFile, root: &Path) -> Result<PdfOutput> {
    let (document, warnings) = compile_cover(meta, root)?;
    let options = typst_pdf::PdfOptions {
        creator: typst::foundations::Smart::Custom(Some("Signatura".to_string())),
        ..typst_pdf::PdfOptions::default()
    };
    let bytes = typst_pdf::pdf(&document, &options).map_err(|errors| {
        let message = errors
            .iter()
            .map(|error| error.message.to_string())
            .collect::<Vec<_>>()
            .join("; ");
        CoreError::Pdf(message)
    })?;
    Ok(PdfOutput {
        bytes,
        page_count: document.pages().len(),
        warnings,
    })
}

/// Rasteriza sólo la portada a PNG.
pub fn export_cover_png(
    meta: &ProjectFile,
    root: &Path,
    pixel_per_pt: f32,
) -> Result<Vec<u8>> {
    let (document, _warnings) = compile_cover(meta, root)?;
    let page = document
        .pages()
        .first()
        .ok_or_else(|| CoreError::Render("la portada no generó ninguna página".to_string()))?;
    let scale = pixel_per_pt.clamp(0.7, 3.0);
    let options = RenderOptions {
        pixel_per_pt: typst::utils::Scalar::new(scale as f64),
        render_bleed: false,
    };
    let pixmap = typst_render::render(page, &options);
    pixmap.encode_png().map_err(|e| CoreError::Render(e.to_string()))
}

fn format_diagnostic(diag: &SourceDiagnostic, world: &BookWorld) -> String {
    let mut text = String::new();
    if let Ok(source) = world.source(world.main) {
        let range = match diag.span.get() {
            DiagSpanKind::Number { id, num, sub_range } if id == world.main => {
                source.range(num, sub_range)
            }
            DiagSpanKind::Range { id, range } if id == world.main => Some(range),
            _ => None,
        };
        if let Some(range) = range {
            let source_text = source.world_text();
            let start = range.start.min(source_text.len());
            let line = source_text
                .get(..start)
                .unwrap_or_default()
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count()
                + 1;
            text.push_str(&format!("Línea {line}: "));
        }
    }
    text.push_str(&diag.message);
    for hint in &diag.hints {
        text.push_str(&format!(" ({})", hint.v));
    }
    text
}

trait SourceTextExt {
    fn world_text(&self) -> &str;
}

impl SourceTextExt for Source {
    fn world_text(&self) -> &str {
        self.text()
    }
}

// ---------------------------------------------------------------------------
// Generación de código Typst
// ---------------------------------------------------------------------------

/// Escapa un texto plano para que Typst lo trate como literal en modo marcado.
pub fn escape_markup(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '#' => out.push_str("\\#"),
            '$' => out.push_str("\\$"),
            '*' => out.push_str("\\*"),
            '_' => out.push_str("\\_"),
            '`' => out.push_str("\\`"),
            '<' => out.push_str("\\<"),
            '>' => out.push_str("\\>"),
            '@' => out.push_str("\\@"),
            '[' => out.push_str("\\["),
            ']' => out.push_str("\\]"),
            '~' => out.push_str("\\~"),
            '-' => out.push_str("\\-"),
            '+' => out.push_str("\\+"),
            '/' => out.push_str("\\/"),
            ':' => out.push_str("\\:"),
            ';' => out.push_str("\\;"),
            '=' => out.push_str("\\="),
            '\n' | '\r' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Cadena literal de Typst (comillas dobles, escapes y controles).
pub fn typst_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Contexto de citación disponible durante el render en línea.
#[derive(Clone, Copy)]
struct CitationCtx<'a> {
    references: &'a [Reference],
    style: CitationStyle,
    numbers: &'a HashMap<String, usize>,
}

struct BodyRenderer<'a> {
    design: &'a DesignConfig,
    book: &'a BookMeta,
    docs: &'a HashMap<String, ProseDoc>,
    body_font: &'a str,
    heading_font: &'a str,
    citations: CitationCtx<'a>,
    out: String,
    emitted: usize,
    body_started: bool,
}

fn generate_typst(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
) -> Result<(String, Vec<String>)> {
    let mut warnings = Vec::new();
    let typo = &meta.design.typography;
    let body_font = resolve_font(&typo.body_font, "Libertinus Serif", &mut warnings);
    let heading_font = resolve_font(&typo.heading_font, "Libertinus Serif", &mut warnings);
    let mono_font = resolve_font(&typo.mono_font, "DejaVu Sans Mono", &mut warnings);

    // Citas: claves en orden de aparición y número para estilos numéricos.
    let cited = collect_cited_keys(outline, documents);
    let numbers: HashMap<String, usize> = cited
        .iter()
        .enumerate()
        .map(|(index, key)| (key.clone(), index + 1))
        .collect();
    let citation_style = meta.design.citations.style;
    for key in &cited {
        if !references.iter().any(|reference| reference.cite_key == *key) {
            warnings.push(format!(
                "La cita «{key}» no corresponde a ninguna fuente de la biblioteca."
            ));
        }
    }

    let mut renderer = BodyRenderer {
        design: &meta.design,
        book: &meta.book,
        docs: documents,
        body_font: &body_font,
        heading_font: &heading_font,
        citations: CitationCtx {
            references,
            style: citation_style,
            numbers: &numbers,
        },
        out: String::new(),
        emitted: 0,
        body_started: false,
    };
    renderer.emit_nodes(&outline.nodes, None, true)?;
    if renderer.emitted == 0 || renderer.out.trim().is_empty() {
        return Err(CoreError::EmptyBook);
    }
    let body = renderer.out;
    let mut source = preamble(meta, &body_font, &heading_font, &mono_font);
    source.push_str(&body);
    // Bibliografía final con las obras realmente citadas.
    if meta.design.citations.show_bibliography && !cited.is_empty() {
        source.push_str(&render_bibliography(&cited, references, citation_style, &numbers));
    }
    Ok((source, warnings))
}

/// Recorre el libro en orden de composición y recoge las claves de cita usadas,
/// sin duplicados y respetando la exclusión de nodos.
pub(crate) fn collect_cited_keys(outline: &Outline, documents: &HashMap<String, ProseDoc>) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    fn visit(
        node: &OutlineNode,
        documents: &HashMap<String, ProseDoc>,
        keys: &mut Vec<String>,
        seen: &mut HashSet<String>,
    ) {
        if !node.include_in_export {
            return;
        }
        if let Some(doc) = documents.get(&node.id) {
            collect_keys_from_doc(&doc.content, keys, seen);
        }
        for child in &node.children {
            visit(child, documents, keys, seen);
        }
    }
    for node in &outline.nodes {
        visit(node, documents, &mut keys, &mut seen);
    }
    keys
}

fn collect_keys_from_doc(nodes: &[ProseNode], keys: &mut Vec<String>, seen: &mut HashSet<String>) {
    for node in nodes {
        if node.node_type == "citation" {
            if let Some(key) = node.attr_str("key") {
                if !key.is_empty() && seen.insert(key.to_string()) {
                    keys.push(key.to_string());
                }
            }
        }
        if !node.content.is_empty() {
            collect_keys_from_doc(&node.content, keys, seen);
        }
    }
}

/// Clave de ordenación alfabética de una fuente (apellido o título).
fn sort_key(reference: &Reference) -> String {
    reference
        .authors
        .first()
        .map(|author| author.family.to_lowercase())
        .filter(|family| !family.trim().is_empty())
        .unwrap_or_else(|| reference.title.to_lowercase())
}

/// Compone la sección final de referencias con las obras realmente citadas.
fn render_bibliography(
    cited: &[String],
    references: &[Reference],
    style: CitationStyle,
    numbers: &HashMap<String, usize>,
) -> String {
    // Estilos numéricos: orden de aparición. Autor-fecha: orden alfabético.
    let ordered: Vec<&Reference> = if style.is_numeric() {
        cited
            .iter()
            .filter_map(|key| references.iter().find(|r| r.cite_key == *key))
            .collect()
    } else {
        let mut refs: Vec<&Reference> = references
            .iter()
            .filter(|r| cited.iter().any(|key| *key == r.cite_key))
            .collect();
        refs.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)).then(a.title.cmp(&b.title)));
        refs
    };
    if ordered.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    out.push_str("#pagebreak(weak: true)\n");
    out.push_str(&format!(
        "#heading(level: 1, outlined: false, bookmarked: true)[{}]\n",
        escape_markup(style.bibliography_title())
    ));
    // Las entradas son párrafos sin sangría y algo más pequeños que el cuerpo.
    out.push_str("#set par(first-line-indent: 0pt, justify: false)\n");
    out.push_str("#set text(size: 0.92em)\n");
    for reference in ordered {
        let number = numbers.get(&reference.cite_key).copied();
        let entry = bibliography_entry(
            style,
            reference,
            if style.is_numeric() { number } else { None },
        );
        out.push_str(&entry);
        out.push_str("\n\n");
    }
    out
}

fn page_geometry(design: &DesignConfig) -> (f64, f64) {
    let page = &design.page;
    page.size
        .dimensions_mm(page.custom_width_mm, page.custom_height_mm)
}

impl<'a> BodyRenderer<'a> {
    fn emit(&mut self, text: &str) {
        self.out.push_str(text);
    }

    fn emit_nodes(
        &mut self,
        nodes: &[OutlineNode],
        parent_kind: Option<NodeKind>,
        parent_included: bool,
    ) -> Result<()> {
        for node in nodes {
            let included = parent_included && node.include_in_export;
            if !included {
                continue;
            }
            self.emit_node(node, parent_kind)?;
            self.emitted += 1;
            self.emit_nodes(&node.children, Some(node.kind), included)?;
        }
        Ok(())
    }

    fn emit_node(&mut self, node: &OutlineNode, parent_kind: Option<NodeKind>) -> Result<()> {
        match node.kind {
            NodeKind::Cover => {
                self.emit_cover(node);
                Ok(())
            }
            NodeKind::Copyright => {
                self.emit_copyright(node);
                Ok(())
            }
            NodeKind::Dedication => {
                self.emit_centered_front(node, false);
                Ok(())
            }
            NodeKind::Epigraph => {
                self.emit_centered_front(node, true);
                Ok(())
            }
            NodeKind::Toc => {
                self.emit_toc(node);
                Ok(())
            }
            NodeKind::Preface => self.emit_titled_front(node),
            NodeKind::Part => {
                self.begin_body()?;
                self.emit("#pagebreak(weak: true)\n");
                let title = fallback_title(node, "Parte");
                self.emit(&format!(
                    "#sig-chapter-title.update({})\n",
                    typst_string(&title)
                ));
                self.emit("#v(27%)\n#align(center)[\n  #text(size: 9pt, tracking: 0.3em, fill: sig-muted, font: sig-heading-font)[PARTE]\n  #v(0.9em)\n");
                self.emit(&format!(
                    "  #heading(level: 1, outlined: true, bookmarked: true)[{}]\n]\n\n",
                    escape_markup(&title)
                ));
                self.emit_scene_break();
                Ok(())
            }
            NodeKind::Chapter => {
                self.begin_body()?;
                self.emit("#pagebreak(weak: true)\n");
                self.emit_body_markers();
                let title = fallback_title(node, "Capítulo");
                self.emit_chapter_heading(&title);
                self.emit_document(node)?;
                Ok(())
            }
            NodeKind::Scene => {
                let inline = parent_kind == Some(NodeKind::Chapter);
                if !inline {
                    self.begin_body()?;
                    self.emit("#pagebreak(weak: true)\n");
                    self.emit_body_markers();
                    if !node.title.trim().is_empty() {
                        self.emit_chapter_heading(node.title.trim());
                    }
                    self.emit_document(node)?;
                } else {
                    self.emit_document(node)?;
                }
                Ok(())
            }
            NodeKind::Appendix => {
                self.begin_body()?;
                self.emit("#pagebreak(weak: true)\n");
                self.emit_body_markers();
                let title = fallback_title(node, "Apéndice");
                self.emit_chapter_heading(&title);
                self.emit_document(node)?;
                Ok(())
            }
        }
    }

    /// Prepara el inicio del cuerpo: asegura página impar (recto) si se
    /// reinicia la numeración y cambia los folios a arábigos.
    fn begin_body(&mut self) -> Result<()> {
        if self.body_started {
            return Ok(());
        }
        self.body_started = true;
        let hf = &self.design.header_footer;
        if hf.restart_page_at_body {
            self.emit("#pagebreak(weak: true, to: \"odd\")\n#counter(page).update(1)\n#set page(numbering: \"1\")\n");
        } else if hf.roman_preliminaries {
            self.emit("#set page(numbering: \"1\")\n");
        }
        Ok(())
    }

    fn emit_body_markers(&mut self) {
        if self.design.header_footer.hide_chapter_first_page {
            self.emit("#metadata(\"sig-chapter-start\")\n");
        }
    }

    fn emit_chapter_heading(&mut self, title: &str) {
        self.emit(&format!(
            "#sig-chapter-title.update({})\n",
            typst_string(title)
        ));
        // Las notas al pie de cada capítulo vuelven a empezar en 1.
        self.emit("#counter(footnote).update(0)\n");
        self.emit(&format!(
            "#heading(level: 1, outlined: true, bookmarked: true)[{}]\n",
            escape_markup(title)
        ));
    }

    fn emit_document(&mut self, node: &OutlineNode) -> Result<()> {
        if let Some(doc) = self.docs.get(&node.id) {
            let mut blocks = String::new();
            let mut endnotes = Vec::new();
            render_blocks(&doc.content, &mut blocks, &mut endnotes, self.citations);
            if !blocks.trim().is_empty() {
                // Un pequeño respiro cuando el documento no empieza por título.
                self.emit(&blocks);
            }
            self.emit_endnotes(&endnotes);
        } else {
            return Err(CoreError::NotFound(format!(
                "documento de «{}»",
                node.ui_title()
            )));
        }
        Ok(())
    }

    /// Emite la lista de notas finales recogidas durante el documento actual.
    fn emit_endnotes(&mut self, endnotes: &[String]) {
        if endnotes.is_empty() {
            return;
        }
        let mut s = String::from("#sig-endnotes(\"NOTAS\",\n");
        for (index, body) in endnotes.iter().enumerate() {
            s.push_str(&format!(
                "  sig-endnote-item({}, [{}]),\n",
                index + 1,
                render_note_body(body)
            ));
        }
        s.push_str(")\n\n");
        self.emit(&s);
    }

    fn emit_toc(&mut self, node: &OutlineNode) {
        self.emit("#pagebreak(weak: true)\n");
        let title = fallback_title(node, "Índice");
        self.emit(&format!(
            "#sig-chapter-title.update({})\n",
            typst_string(&title)
        ));
        self.emit(&format!(
            "#heading(level: 1, outlined: false, bookmarked: true)[{}]\n",
            escape_markup(&title)
        ));
        self.emit("#outline(title: none, depth: 4)\n\n");
    }

    fn emit_cover(&mut self, node: &OutlineNode) {
        let _ = node;
        let s = cover_page(self.design, self.book, self.body_font, self.heading_font);
        self.emit(&s);
    }

    fn emit_copyright(&mut self, node: &OutlineNode) {
        self.emit("#pagebreak(weak: true)\n");
        self.emit(&format!(
            "#sig-chapter-title.update({})\n",
            typst_string(&fallback_title(node, "Créditos"))
        ));
        self.emit("#v(1fr)\n#[\n  #set text(size: 0.82em, fill: sig-muted)\n  #set par(first-line-indent: 0pt, justify: false, spacing: 0.65em, leading: 0.62em)\n");
        let doc = self.docs.get(&node.id);
        let has_text = doc.is_some_and(|d| !d.is_empty());
        let mut endnotes = Vec::new();
        if has_text {
            let doc = doc.expect("comprobado con is_some_and");
            let mut blocks = String::new();
            render_blocks(&doc.content, &mut blocks, &mut endnotes, self.citations);
            self.emit(&blocks);
        } else {
            let book = self.book;
            let author = fallback_title_text(&book.author, "el autor");
            self.emit(&format!(
                "  {} \\\n  {} \\\n  Todos los derechos reservados.\n",
                escape_markup(&format!("© {} {}", book.year, author)),
                escape_markup(book.title.trim())
            ));
        }
        self.emit("]\n\n");
        self.emit_endnotes(&endnotes);
    }

    fn emit_centered_front(&mut self, node: &OutlineNode, italic: bool) {
        self.emit("#pagebreak(weak: true)\n");
        self.emit(&format!(
            "#sig-chapter-title.update({})\n",
            typst_string(&fallback_title(node, node.kind.label()))
        ));
        let Some(doc) = self.docs.get(&node.id) else {
            return;
        };
        if doc.is_empty() {
            return;
        }
        let mut blocks = String::new();
        let mut endnotes = Vec::new();
        render_blocks(&doc.content, &mut blocks, &mut endnotes, self.citations);
        self.emit("#v(24%)\n#pad(left: 11%, right: 11%)[\n  #set par(first-line-indent: 0pt, justify: false, spacing: 0.75em, leading: 0.72em)\n");
        if italic {
            self.emit("  #set text(style: \"italic\", size: 1.04em)\n");
        }
        self.emit("  #align(center)[\n");
        self.emit(&blocks);
        self.emit("  ]\n]\n\n");
        self.emit_endnotes(&endnotes);
    }

    fn emit_titled_front(&mut self, node: &OutlineNode) -> Result<()> {
        self.emit("#pagebreak(weak: true)\n");
        let title = fallback_title(node, node.kind.label());
        self.emit(&format!(
            "#sig-chapter-title.update({})\n",
            typst_string(&title)
        ));
        self.emit(&format!(
            "#heading(level: 1, outlined: true, bookmarked: true)[{}]\n",
            escape_markup(&title)
        ));
        self.emit_document(node)
    }

    fn emit_scene_break(&mut self) {
        self.emit("#sig-scene-break()\n\n");
    }
}

fn fallback_title(node: &OutlineNode, fallback: &str) -> String {
    let trimmed = node.title.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn fallback_title_text<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = value.trim();
    if trimmed.is_empty() { fallback } else { trimmed }
}

fn cover_palette(background: CoverBackground, title: &str) -> (&'static str, &'static str, &'static str) {
    let _ = title;
    match background {
        CoverBackground::Paper => ("#f2ecdf", "#27231e", "#8b4a32"),
        CoverBackground::Ink => ("#1c2220", "#f1ebdf", "#c8a27c"),
        CoverBackground::Oxblood => ("#4a211b", "#f4e9dc", "#d9b38c"),
        CoverBackground::Forest => ("#1f332c", "#f0eadc", "#cbb27a"),
        CoverBackground::Slate => ("#1f2833", "#eef0f2", "#c7a576"),
    }
}

/// Genera la página completa de la portada (fondo + capas o composición clásica).
fn cover_page(design: &DesignConfig, book: &BookMeta, body_font: &str, heading_font: &str) -> String {
    let cover = &design.cover;
    let (bg, ink, accent) = cover_palette(cover.background, &book.title);
    let (_, height_mm) = page_geometry(design);

    let mut s = String::new();
    s.push_str(&format!(
        "#page(margin: 0pt, numbering: none, header: none, footer: none, fill: rgb(\"{bg}\"))[\n"
    ));
    let image = cover.background_image.trim();
    if !image.is_empty() {
        s.push_str(&format!(
            "  #place(top + left, image({}, width: 100%, height: 100%))\n",
            typst_string(image)
        ));
    }
    if cover.layers.is_empty() {
        s.push_str(&cover_auto_layout(book, &ink, &accent, heading_font, body_font));
    } else {
        for layer in &cover.layers {
            s.push_str(&cover_layer_markup(layer, book, &ink, heading_font, height_mm));
        }
    }
    s.push_str("]\n\n");
    s
}

/// Composición editorial clásica: editorial arriba, título en el centro y autor
/// abajo. Se usa cuando la portada no define capas personalizadas.
fn cover_auto_layout(book: &BookMeta, ink: &str, accent: &str, heading_font: &str, body_font: &str) -> String {
    let title = fallback_title_text(&book.title, "Libro sin título");
    let author = fallback_title_text(&book.author, "Anónimo");
    let publisher = book.publisher.trim();

    let mut s = String::new();
    s.push_str("  #block(width: 100%, height: 100%, inset: (left: 21mm, right: 21mm, top: 27mm, bottom: 25mm))[\n");
    s.push_str("    #set par(first-line-indent: 0pt, justify: false, leading: 0.62em)\n");
    s.push_str(&format!(
        "    #set text(fill: rgb(\"{ink}\"), font: {heading})\n",
        heading = typst_string(heading_font)
    ));
    if !publisher.is_empty() {
        s.push_str(&format!(
            "    #align(center)[#text(size: 8.5pt, tracking: 0.3em, fill: rgb(\"{accent}\"))[{}]]\n",
            escape_markup(&publisher.to_uppercase())
        ));
    }
    s.push_str("    #v(1fr)\n    #align(center)[\n");
    s.push_str(&format!(
        "      #text(size: 32pt, weight: \"bold\")[{}]\n",
        escape_markup(title)
    ));
    if !book.subtitle.trim().is_empty() {
        s.push_str(&format!(
            "      #v(0.6em)\n      #line(length: 22%, stroke: 0.6pt + rgb(\"{accent}\"))\n      #v(0.85em)\n      #text(size: 14pt, style: \"italic\", font: {body})[{}]\n",
            escape_markup(book.subtitle.trim()),
            body = typst_string(body_font)
        ));
    }
    s.push_str("    ]\n    #v(1fr)\n    #align(center)[\n");
    s.push_str(&format!(
        "      #line(length: 24%, stroke: 0.5pt + rgb(\"{accent}\"))\n      #v(0.75em)\n      #text(size: 11.5pt, tracking: 0.14em)[{}]\n",
        escape_markup(&author.to_uppercase())
    ));
    if book.year > 0 {
        s.push_str(&format!(
            "      #v(0.55em)\n      #text(size: 8.5pt, tracking: 0.18em, fill: rgb(\"{accent}\"))[{}]\n",
            book.year
        ));
    }
    s.push_str("    ]\n  ]\n");
    s
}

/// Texto que muestra una capa: el explícito o el del libro según el rol.
fn cover_layer_text(layer: &CoverLayer, book: &BookMeta) -> String {
    if !layer.text.trim().is_empty() {
        return layer.text.trim().to_string();
    }
    match layer.role {
        CoverLayerRole::Title => fallback_title_text(&book.title, "Libro sin título").to_string(),
        CoverLayerRole::Subtitle => book.subtitle.trim().to_string(),
        CoverLayerRole::Author => fallback_title_text(&book.author, "Anónimo").to_string(),
        CoverLayerRole::Publisher => book.publisher.trim().to_string(),
        CoverLayerRole::Year => {
            if book.year > 0 {
                book.year.to_string()
            } else {
                String::new()
            }
        }
        CoverLayerRole::Text => String::new(),
    }
}

/// Marca Typst de una capa de portada, posicionada por porcentaje de altura.
fn cover_layer_markup(
    layer: &CoverLayer,
    book: &BookMeta,
    ink: &str,
    heading_font: &str,
    height_mm: f64,
) -> String {
    let text = cover_layer_text(layer, book);
    if text.trim().is_empty() {
        return String::new();
    }
    let dy = (layer.y_percent.clamp(0.0, 100.0) / 100.0) * height_mm;
    let align = match layer.align {
        CoverAlign::Left => "left",
        CoverAlign::Center => "center",
        CoverAlign::Right => "right",
    };
    let font = if layer.font.trim().is_empty() {
        heading_font
    } else {
        layer.font.trim()
    };
    let color = if layer.color.trim().is_empty() {
        ink
    } else {
        layer.color.trim()
    };
    let weight = if layer.bold { "\"bold\"" } else { "\"regular\"" };
    let style = if layer.italic { "\"italic\"" } else { "\"normal\"" };
    format!(
        "  #place(top + {align}, dy: {dy:.2}mm)[#text(size: {:.1}pt, font: {}, weight: {}, style: {}, fill: rgb(\"{}\"))[{}]]\n",
        layer.size_pt.clamp(4.0, 200.0),
        typst_string(font),
        weight,
        style,
        color,
        escape_markup(&text)
    )
}

fn accent_for(meta: &ProjectFile) -> &'static str {
    match meta.design.cover.background {
        CoverBackground::Paper => "#8b4a32",
        CoverBackground::Ink => "#8b4a32",
        CoverBackground::Oxblood => "#8a3d30",
        CoverBackground::Forest => "#2f6b5f",
        CoverBackground::Slate => "#7a3b2e",
    }
}

fn preamble(meta: &ProjectFile, body_font: &str, heading_font: &str, mono_font: &str) -> String {
    let design = &meta.design;
    let typo = &design.typography;
    let page = &design.page;
    let hf = &design.header_footer;
    let book = &meta.book;
    let (width_mm, height_mm) = page_geometry(design);
    let accent = accent_for(meta);

    let inside = page.margin_inside_mm + page.gutter_mm;
    let outside = page.margin_outside_mm;
    let top = page.margin_top_mm;
    let bottom = page.margin_bottom_mm;
    let margins = if page.mirror_margins {
        format!(
            "(inside: {inside}mm, outside: {outside}mm, top: {top}mm, bottom: {bottom}mm)"
        )
    } else {
        format!("(left: {inside}mm, right: {outside}mm, top: {top}mm, bottom: {bottom}mm)")
    };

    let body_size = typo.body_size_pt.clamp(7.0, 20.0);
    let leading = (typo.line_height - 1.0).clamp(0.1, 1.4);
    let indent = typo.first_line_indent_em.max(0.0);
    let spacing = typo.paragraph_spacing_em.max(0.0);
    let justify = if typo.justify { "true" } else { "false" };
    let hyphenate = if typo.hyphenate { "true" } else { "false" };
    let chapter_align = match typo.chapter_title_align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
    };
    let lang = if book.language.trim().is_empty() {
        "es"
    } else {
        book.language.trim()
    };
    let initial_numbering = if hf.roman_preliminaries { "i" } else { "1" };

    let header_mode = |mode: HeaderMode| match mode {
        HeaderMode::Blank => "blank",
        HeaderMode::BookTitle => "book",
        HeaderMode::ChapterTitle => "chapter",
    };
    let show_header = hf.show_header;
    let show_page = hf.show_page_number;
    let hide_first = hf.hide_chapter_first_page;

    let cover_accent = cover_palette(design.cover.background, &book.title).2;

    let mut s = String::with_capacity(8192);
    s.push_str("// Generado automáticamente por Signatura. No editar a mano.\n");
    s.push_str(&format!(
        "#set document(title: {}, author: ({}))\n",
        typst_string(&book.title),
        typst_string(&book.author)
    ));
    s.push_str(&format!(
        "#let sig-book-title = state(\"sig-book-title\", {})\n",
        typst_string(&book.title)
    ));
    s.push_str("#let sig-chapter-title = state(\"sig-chapter-title\", \"\")\n");
    s.push_str(&format!("#let sig-accent = rgb(\"{accent}\")\n"));
    s.push_str("#let sig-ink = rgb(\"#1d1b18\")\n");
    s.push_str("#let sig-muted = rgb(\"#6c675e\")\n");
    s.push_str("#let sig-rule = rgb(\"#d8d2c6\")\n");
    s.push_str("#let sig-code-bg = rgb(\"#f2efe9\")\n");
    s.push_str(&format!("#let sig-cover-accent = rgb(\"{cover_accent}\")\n"));
    s.push_str(&format!("#let sig-body-font = {}\n", typst_string(body_font)));
    s.push_str(&format!(
        "#let sig-heading-font = {}\n",
        typst_string(heading_font)
    ));
    s.push_str(&format!("#let sig-mono-font = {}\n", typst_string(mono_font)));
    s.push_str(&format!("#let sig-body-size = {body_size}pt\n"));
    s.push_str(&format!("#let sig-even-header = \"{}\"\n", header_mode(hf.even_header)));
    s.push_str(&format!("#let sig-odd-header = \"{}\"\n", header_mode(hf.odd_header)));
    s.push_str(&format!("#let sig-show-header = {show_header}\n"));
    s.push_str(&format!("#let sig-show-page = {show_page}\n"));
    s.push_str(&format!("#let sig-hide-first = {hide_first}\n"));
    s.push_str(&format!("#let sig-body-justify = {justify}\n"));
    s.push_str(&format!("#let sig-body-hyphenate = {hyphenate}\n"));
    s.push_str("\n// ── Utilidades de composición ──────────────────────────────────────────\n");
    s.push_str(
        r#"#let sig-scene-break() = {
  v(0.6em)
  align(center, text(fill: sig-accent, size: 0.9em, tracking: 0.9em)[• • •])
  v(0.6em)
}

#let sig-blockquote(body) = block(
  width: 100%,
  inset: (left: 1.15em, right: 0.35em),
  stroke: (left: 1.15pt + sig-accent),
  above: 1.1em,
  below: 1.1em,
  {
    set par(first-line-indent: 0pt, justify: false, leading: 0.68em)
    set text(style: "italic", size: 0.98em)
    body
  },
)

#let sig-bullet(..items) = list(tight: false, ..items)
#let sig-numbered(start: 1, ..items) = enum(start: start, tight: false, ..items)

#let sig-code(lang: none, code: "") = block(
  width: 100%,
  fill: sig-code-bg,
  stroke: (left: 2pt + sig-accent),
  inset: (left: 9pt, right: 9pt, top: 8pt, bottom: 8pt),
  above: 1em,
  below: 1em,
  radius: 1pt,
  {
    set par(first-line-indent: 0pt, justify: false, leading: 0.55em)
    set text(font: sig-mono-font, size: 0.84em)
    if lang == none { raw(block: true, code) } else { raw(block: true, lang: lang, code) }
  },
)

#let sig-table(columns: 1, ..cells) = {
  set par(first-line-indent: 0pt, justify: false, leading: 0.58em, spacing: 0.35em)
  set text(size: 0.9em)
  table(
    columns: columns,
    stroke: 0.45pt + sig-rule,
    inset: (x: 6pt, y: 5pt),
    align: left + top,
    ..cells,
  )
}

#let sig-scene-title(body) = {
  v(0.95em)
  align(center, text(font: sig-heading-font, style: "italic", weight: "medium", size: sig-body-size * 1.07, body))
  v(0.45em)
}

// Notas finales: numeración y lista al cierre del documento.
#let sig-endnote-ref(n) = super[#text(fill: sig-accent, weight: "bold")[#n]]

#let sig-endnote-item(n, body) = grid(
  columns: (1.6em, 1fr),
  column-gutter: 0.4em,
  align: (right + top, left + top),
  text(fill: sig-accent, weight: "bold")[#n],
  body,
)

#let sig-endnotes(title, ..items) = block(width: 100%, above: 1.8em, below: 1em, {
  set par(first-line-indent: 0pt, justify: false, leading: 0.62em, spacing: 0.55em)
  set text(size: 0.88em)
  line(length: 26%, stroke: 0.5pt + sig-rule)
  v(0.55em)
  text(size: 0.78em, weight: "bold", tracking: 0.12em, fill: sig-muted)[#title]
  v(0.45em)
  for item in items.pos() { item }
})

#let sig-chapter-heading(body) = block(width: 100%, above: 0pt, below: 1.25em, {
  set par(first-line-indent: 0pt, justify: false)
  set text(font: sig-heading-font, weight: "bold", size: sig-body-size * 1.9, fill: sig-ink)
  body
})

"#,
    );

    // Mostrar títulos con la jerarquía definida por la plantilla.
    s.push_str(&format!(
        r#"#show heading.where(level: 1): it => {{
  block(width: 100%, above: 0pt, below: 1.25em)[
    #set par(first-line-indent: 0pt, justify: false)
    #set text(font: sig-heading-font, weight: "bold", size: sig-body-size * 1.9, fill: sig-ink)
    #align({chapter_align}, it.body)
    {ornament}
  ]
}}

#show heading.where(level: 2): it => block(width: 100%, above: 1.35em, below: 0.55em, {{
  set par(first-line-indent: 0pt, justify: false)
  set text(font: sig-heading-font, weight: "bold", size: sig-body-size * 1.32, fill: sig-ink)
  it.body
}})

#show heading.where(level: 3): it => block(width: 100%, above: 1.2em, below: 0.45em, {{
  set par(first-line-indent: 0pt, justify: false)
  set text(font: sig-heading-font, weight: "bold", size: sig-body-size * 1.12, fill: sig-ink)
  it.body
}})

#show heading.where(level: 4): it => block(width: 100%, above: 1.05em, below: 0.4em, {{
  set par(first-line-indent: 0pt, justify: false)
  set text(font: sig-heading-font, weight: "bold", style: "italic", size: sig-body-size * 1.0, fill: sig-ink)
  it.body
}})

"#,
        ornament = if chapter_align == "center" {
            "#v(0.55em)\n    #align(center, line(length: 16%, stroke: 0.6pt + sig-accent))"
        } else {
            "#v(0.48em)\n    #align(left, line(length: 11%, stroke: 0.7pt + sig-accent))"
        }
    ));

    // figuras numeradas con un pie discreto y coherente con el libro.
    s.push_str(
        r#"#show figure: set block(above: 1.3em, below: 1.3em)
#show figure.caption: set text(size: 0.86em, fill: sig-muted)

"#,
    );

    // Configuración de página, encabezados y pies.
    s.push_str(&format!(
        r#"#set page(
  width: {width_mm}mm,
  height: {height_mm}mm,
  margin: {margins},
  numbering: "{initial_numbering}",
  header: context {{
    if sig-show-header {{
      let p = here().page()
      let mode = if calc.even(p) {{ sig-even-header }} else {{ sig-odd-header }}
      let label = if mode == "book" {{ sig-book-title.get() }} else if mode == "chapter" {{ sig-chapter-title.get() }} else {{ "" }}
      if label != "" {{
        set text(size: 8pt, fill: sig-muted, font: sig-heading-font, tracking: 0.03em)
        if calc.even(p) {{ align(left, label) }} else {{ align(right, label) }}
      }}
    }}
  }},
  footer: context {{
    if sig-show-page {{
      let p = here().page()
      let chapter-pages = query(metadata.where(value: "sig-chapter-start")).map(m => m.location().page())
      if not (sig-hide-first and p in chapter-pages) {{
        align(center, text(size: 8.5pt, fill: sig-muted, font: sig-heading-font)[#counter(page).display()])
      }}
    }}
  }},
)

#set text(
  font: (sig-body-font, "Libertinus Serif"),
  size: sig-body-size,
  lang: "{lang}",
  hyphenate: sig-body-hyphenate,
  fill: sig-ink,
)

#set par(
  justify: sig-body-justify,
  leading: {leading}em,
  first-line-indent: {indent}em,
  spacing: {spacing}em,
  linebreaks: "optimized",
)

#show raw.where(block: true): set align(left)
#show outline.entry.where(level: 1): set text(weight: "bold")
#show outline.entry: set block(above: 0.55em, below: 0.15em)

"#,
        lang = lang.replace('"', ""),
    ));
    s
}

// ---------------------------------------------------------------------------
// Render de bloques ProseMirror → Typst
// ---------------------------------------------------------------------------

/// Recoge las notas finales que aparecen en un documento siguiendo el orden
/// de lectura; las notas al pie se delegan a Typst.
fn render_blocks(
    nodes: &[ProseNode],
    out: &mut String,
    endnotes: &mut Vec<String>,
    citations: CitationCtx,
) {
    for node in nodes {
        match node.node_type.as_str() {
            "paragraph" => {
                let inline = render_inline(&node.content, endnotes, citations);
                if !inline.trim().is_empty() {
                    out.push_str(&inline);
                    out.push_str("\n\n");
                }
            }
            "heading" => {
                let level = node.attr_u64("level").unwrap_or(1).clamp(1, 3) + 1;
                let inline = render_inline(&node.content, endnotes, citations);
                if !inline.trim().is_empty() {
                    out.push_str(&format!(
                        "#heading(level: {level}, outlined: true, bookmarked: true)[{inline}]\n\n"
                    ));
                }
            }
            "blockquote" => {
                let mut inner = String::new();
                render_blocks(&node.content, &mut inner, endnotes, citations);
                if !inner.trim().is_empty() {
                    out.push_str("#sig-blockquote[\n");
                    out.push_str(&inner);
                    out.push_str("]\n\n");
                }
            }
            "bulletList" => render_list("sig-bullet", node, out, endnotes, citations),
            "orderedList" => {
                let start = node.attr_u64("start").unwrap_or(1).max(1);
                let mut items = String::new();
                for child in &node.content {
                    if child.node_type == "listItem" {
                        render_list_item(child, &mut items, endnotes, citations);
                    }
                }
                if !items.is_empty() {
                    out.push_str(&format!("#sig-numbered(start: {start},\n{items})\n\n"));
                }
            }
            "codeBlock" => {
                let code = collect_text(&node.content);
                let lang = node.attr_str("language").unwrap_or("").trim();
                if lang.is_empty() {
                    out.push_str(&format!("#sig-code(code: {})\n\n", typst_string(&code)));
                } else {
                    out.push_str(&format!(
                        "#sig-code(lang: {}, code: {})\n\n",
                        typst_string(lang),
                        typst_string(&code)
                    ));
                }
            }
            "horizontalRule" => out.push_str("#sig-scene-break()\n\n"),
            "table" => render_table(node, out, endnotes, citations),
            "image" => render_image(node, out),
            "text" | "hardBreak" => {
                // Texto suelto a nivel de bloque: se envuelve en un párrafo.
                let inline = render_inline(std::slice::from_ref(node), endnotes, citations);
                if !inline.trim().is_empty() {
                    out.push_str(&inline);
                    out.push_str("\n\n");
                }
            }
            // Nodos desconocidos (por ejemplo imágenes en fases futuras): se
            // intenta dibujar su contenido interno para no perder texto.
            _ => {
                if !node.content.is_empty() && node.node_type != "image" {
                    render_blocks(&node.content, out, endnotes, citations);
                }
            }
        }
    }
}

fn render_list(
    function: &str,
    node: &ProseNode,
    out: &mut String,
    endnotes: &mut Vec<String>,
    citations: CitationCtx,
) {
    let mut items = String::new();
    for child in &node.content {
        if child.node_type == "listItem" {
            render_list_item(child, &mut items, endnotes, citations);
        }
    }
    if !items.is_empty() {
        out.push_str(&format!("#{function}(\n{items})\n\n"));
    }
}

fn render_list_item(
    item: &ProseNode,
    out: &mut String,
    endnotes: &mut Vec<String>,
    citations: CitationCtx,
) {
    let mut inner = String::new();
    for child in &item.content {
        match child.node_type.as_str() {
            "paragraph" => {
                let inline = render_inline(&child.content, endnotes, citations);
                if !inline.trim().is_empty() {
                    inner.push_str(&inline);
                    inner.push_str("\n\n");
                }
            }
            "bulletList" => render_list("sig-bullet", child, &mut inner, endnotes, citations),
            "orderedList" => {
                let start = child.attr_u64("start").unwrap_or(1).max(1);
                let mut sub = String::new();
                for sub_item in &child.content {
                    if sub_item.node_type == "listItem" {
                        render_list_item(sub_item, &mut sub, endnotes, citations);
                    }
                }
                if !sub.is_empty() {
                    inner.push_str(&format!("#sig-numbered(start: {start},\n{sub})\n\n"));
                }
            }
            _ => render_blocks(std::slice::from_ref(child), &mut inner, endnotes, citations),
        }
    }
    out.push_str(&format!("  [{inner}],\n"));
}

/// Dibuja una imagen ProseMirror como `#image` de Typst. Si lleva pie, la
/// envuelve en una `figure` numerada automáticamente; `align` y `width`
/// (porcentaje) controlan la maquetación.
fn render_image(node: &ProseNode, out: &mut String) {
    let src = node.attr_str("src").unwrap_or("").trim();
    if src.is_empty() {
        return;
    }
    let align = match node.attr_str("align").unwrap_or("center") {
        "left" => "left",
        "right" => "right",
        _ => "center",
    };
    let width = node.attr_u64("width").unwrap_or(100).clamp(1, 100);
    let width_arg = if width >= 100 {
        String::new()
    } else {
        format!(", width: {width}%")
    };
    let alt = node.attr_str("alt").unwrap_or("").trim();
    let alt_arg = if alt.is_empty() {
        String::new()
    } else {
        format!(", alt: {}", typst_string(alt))
    };
    let image = format!("image({}{}{})", typst_string(src), width_arg, alt_arg);
    let caption = node.attr_str("caption").unwrap_or("").trim();
    let figure = if caption.is_empty() {
        format!("#align({align})[{image}]\n\n")
    } else {
        format!(
            "#align({align})[#figure({image}, caption: [{}], supplement: [Figura])]\n\n",
            escape_markup(caption)
        )
    };
    out.push_str(&figure);
}

fn render_table(node: &ProseNode, out: &mut String, endnotes: &mut Vec<String>, citations: CitationCtx) {
    let rows: Vec<&ProseNode> = node
        .content
        .iter()
        .filter(|child| child.node_type == "tableRow")
        .collect();
    let columns = rows
        .iter()
        .map(|row| row.content.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let mut cells = String::new();
    for row in &rows {
        let is_header = !row.content.is_empty()
            && row
                .content
                .iter()
                .all(|cell| cell.node_type == "tableHeader");
        let mut rendered_cells = String::new();
        for cell in &row.content {
            let mut inner = String::new();
            render_blocks(&cell.content, &mut inner, endnotes, citations);
            rendered_cells.push_str(&format!("  [{inner}],\n"));
        }
        if is_header {
            cells.push_str("  table.header(\n");
            cells.push_str(&rendered_cells);
            cells.push_str("  ),\n");
        } else {
            cells.push_str(&rendered_cells);
        }
    }
    if !cells.is_empty() {
        out.push_str(&format!("#sig-table(columns: {columns},\n{cells})\n\n"));
    }
}

/// Convierte el texto plano de una nota en marcado Typst escapado, respetando
/// saltos de línea y párrafos.
fn render_note_body(body: &str) -> String {
    let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return "…".to_string();
    }
    let mut paragraphs: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for line in trimmed.lines() {
        if line.trim().is_empty() {
            if !lines.is_empty() {
                paragraphs.push(lines.join("#linebreak()\n"));
                lines.clear();
            }
        } else {
            lines.push(escape_markup(line.trim_end()));
        }
    }
    if !lines.is_empty() {
        paragraphs.push(lines.join("#linebreak()\n"));
    }
    paragraphs.join("\n\n")
}

fn render_inline(nodes: &[ProseNode], endnotes: &mut Vec<String>, citations: CitationCtx) -> String {
    let mut out = String::new();
    for node in nodes {
        match node.node_type.as_str() {
            // Cita bibliográfica: se formatea según el estilo del libro.
            "citation" => {
                let key = node.attr_str("key").unwrap_or("");
                if key.is_empty() {
                    continue;
                }
                match citations.references.iter().find(|r| r.cite_key == key) {
                    Some(reference) => {
                        let number = citations.numbers.get(key).copied();
                        let text = in_text_citation(citations.style, reference, number);
                        out.push_str(&escape_markup(&text));
                    }
                    // La fuente no existe en la biblioteca: se muestra la clave.
                    None => out.push_str(&escape_markup(&format!("[{key}]"))),
                }
            }
            // Referencia a nota: `kind` distingue nota al pie de nota final.
            "noteReference" => {
                let kind = node.attr_str("kind").unwrap_or("footnote");
                let body = node.attr_str("body").unwrap_or("");
                if kind == "endnote" {
                    endnotes.push(body.to_string());
                    out.push_str(&format!("#sig-endnote-ref({})", endnotes.len()));
                } else {
                    out.push_str(&format!("#footnote[{}]", render_note_body(body)));
                }
            }
            "text" => {
                let text = node.text.as_deref().unwrap_or("");
                if text.is_empty() {
                    continue;
                }
                let is_code = node.marks.iter().any(|m| m.mark_type == "code");
                let mut rendered = if is_code {
                    format!("#raw({})", typst_string(text))
                } else {
                    escape_markup(text)
                };
                for mark in &node.marks {
                    rendered = match mark.mark_type.as_str() {
                        "bold" | "strong" => format!("#strong[{rendered}]"),
                        "italic" | "em" => format!("#emph[{rendered}]"),
                        "strike" => format!("#strike[{rendered}]"),
                        "underline" => format!("#underline[{rendered}]"),
                        "code" => rendered,
                        "link" => {
                            let href = mark.attr_str("href").unwrap_or("");
                            if href.is_empty() {
                                rendered
                            } else {
                                format!("#link({})[{rendered}]", typst_string(href))
                            }
                        }
                        _ => rendered,
                    };
                }
                out.push_str(&rendered);
            }
            "hardBreak" => out.push_str("#linebreak()\n"),
            _ => {
                if let Some(text) = &node.text {
                    out.push_str(&escape_markup(text));
                } else if !node.content.is_empty() {
                    out.push_str(&render_inline(&node.content, endnotes, citations));
                }
            }
        }
    }
    out
}

fn collect_text(nodes: &[ProseNode]) -> String {
    let mut out = String::new();
    fn rec(nodes: &[ProseNode], out: &mut String) {
        for node in nodes {
            if let Some(text) = &node.text {
                out.push_str(text);
            } else if node.node_type == "hardBreak" {
                out.push('\n');
            } else if !node.content.is_empty() {
                rec(&node.content, out);
            }
            if node.node_type == "paragraph" {
                out.push('\n');
            }
        }
    }
    rec(nodes, &mut out);
    out.trim_end_matches('\n').to_string()
}

// Evita que el compilador marque como no usado el helper de diagnóstico.
#[allow(dead_code)]
fn _assert_world_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<BookWorld>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapa_marcado_y_cadenas() {
        assert_eq!(escape_markup("# Título *raro* [x]"), "\\# Título \\*raro\\* \\[x\\]");
        assert_eq!(typst_string("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }

    #[test]
    fn exporta_un_libro_minimo_a_pdf_con_typst() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Prueba de exportación",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();

        let pdf = export_pdf(
            &project.meta,
            &project.outline,
            &project.documents,
            &[],
            &project.root,
        )
        .unwrap();
        assert!(pdf.bytes.starts_with(b"%PDF-"));
        assert!(pdf.page_count > 0);
    }

    #[test]
    fn aplica_las_opciones_editoriales_al_codigo_typst() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Prueba de diseño",
            "Autora",
            "Subtítulo",
            "Sello",
            "es",
            "blanco",
        )
        .unwrap();
        let mut meta = project.meta.clone();
        meta.design.page.size = PageSize::Custom;
        meta.design.page.custom_width_mm = 180.0;
        meta.design.page.custom_height_mm = 240.0;
        meta.design.typography.body_font = "Inter".to_string();
        meta.design.typography.body_size_pt = 12.5;
        meta.design.cover.background = CoverBackground::Forest;

        let (source, _) = generate_typst(&meta, &project.outline, &project.documents, &[]).unwrap();
        assert!(source.contains("width: 180mm"));
        assert!(source.contains("height: 240mm"));
        assert!(source.contains("#let sig-body-font = \"Inter\""));
        assert!(source.contains("#let sig-body-size = 12.5pt"));
        assert!(source.contains("rgb(\"#1f332c\")"));
    }

    #[test]
    fn las_fuentes_editoriales_estan_disponibles() {
        let fonts = available_fonts();
        for expected in ["EB Garamond", "Source Serif 4", "Inter", "JetBrains Mono", "Libertinus Serif"] {
            assert!(
                fonts.iter().any(|f| f == expected),
                "falta la fuente {expected} en {fonts:?}"
            );
        }
    }

    fn nota_prose(kind: &str, body: &str) -> ProseNode {
        let mut attrs = serde_json::Map::new();
        attrs.insert("id".to_string(), serde_json::Value::String("n1".to_string()));
        attrs.insert("kind".to_string(), serde_json::Value::String(kind.to_string()));
        attrs.insert("body".to_string(), serde_json::Value::String(body.to_string()));
        ProseNode {
            node_type: "noteReference".to_string(),
            attrs,
            ..Default::default()
        }
    }

    #[test]
    fn renderiza_notas_al_pie_y_notas_finales() {
        let meta = ProjectFile::default();
        let mut chapter = OutlineNode::new(NodeKind::Chapter, "Capítulo con notas");
        chapter.id = "cap-notas".to_string();
        let outline = Outline {
            version: 1,
            nodes: vec![chapter],
        };

        let parrafo = ProseNode {
            node_type: "paragraph".to_string(),
            content: vec![
                ProseNode {
                    node_type: "text".to_string(),
                    text: Some("Una afirmación".to_string()),
                    ..Default::default()
                },
                nota_prose("footnote", "Fuente *citada* #1"),
                ProseNode {
                    node_type: "text".to_string(),
                    text: Some(" y otra".to_string()),
                    ..Default::default()
                },
                nota_prose("endnote", "Comentario final con [corchetes]"),
            ],
            ..Default::default()
        };
        let doc = ProseDoc {
            node_type: "doc".to_string(),
            content: vec![parrafo],
        };
        let mut docs = HashMap::new();
        docs.insert("cap-notas".to_string(), doc);

        let (source, _) = generate_typst(&meta, &outline, &docs, &[]).unwrap();
        assert!(source.contains("#footnote[Fuente \\*citada\\* \\#1]"));
        assert!(source.contains("#sig-endnote-ref(1)"));
        assert!(source.contains("sig-endnote-item(1, [Comentario final con \\[corchetes\\]])"));
        assert!(source.contains("#counter(footnote).update(0)"));

        // La composición real valida la sintaxis Typst de ambas notas.
        let compiled = compile_book(&meta, &outline, &docs, &[], Path::new(".")).unwrap();
        assert!(!compiled.document.pages().is_empty());
    }

    #[test]
    fn compone_un_libro_con_imagen_desde_assets() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Libro con imagen",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();

        // Un PNG 1×1 válido codificado en base64.
        let png = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")
            .unwrap();
        let asset = project.import_asset_bytes("foto.png", &png).unwrap();
        assert!(asset.path.starts_with("assets/"));
        assert!(project.root.join(&asset.path).is_file());

        let mut chapter = OutlineNode::new(NodeKind::Chapter, "Con figura");
        chapter.id = "cap-img".to_string();
        let outline = Outline {
            version: 1,
            nodes: vec![chapter],
        };

        let mut attrs = serde_json::Map::new();
        attrs.insert("src".to_string(), serde_json::Value::String(asset.path.clone()));
        attrs.insert(
            "caption".to_string(),
            serde_json::Value::String("Una figura de prueba".to_string()),
        );
        attrs.insert("align".to_string(), serde_json::Value::String("center".to_string()));
        let image_node = ProseNode {
            node_type: "image".to_string(),
            attrs,
            ..Default::default()
        };
        let parrafo = ProseNode {
            node_type: "paragraph".to_string(),
            content: vec![ProseNode {
                node_type: "text".to_string(),
                text: Some("Texto con figura.".to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let doc = ProseDoc {
            node_type: "doc".to_string(),
            content: vec![parrafo, image_node],
        };
        let mut docs = HashMap::new();
        docs.insert("cap-img".to_string(), doc);

        let (source, _) = generate_typst(&project.meta, &outline, &docs, &[]).unwrap();
        assert!(source.contains(&format!("image(\"{}\"", asset.path)));
        assert!(source.contains("figure("));
        assert!(source.contains("caption: [Una figura de prueba]"));

        // Exportación real: Typst resuelve la ruta relativa contra la raíz.
        let pdf = export_pdf(&project.meta, &outline, &docs, &[], &project.root).unwrap();
        assert!(pdf.bytes.starts_with(b"%PDF-"));
        assert!(pdf.page_count > 0);
    }

    #[test]
    fn compone_citas_y_bibliografia_en_el_pdf() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Libro con citas",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();

        // Una fuente en la biblioteca.
        let mut reference = crate::references::Reference::new(crate::references::ReferenceKind::Book);
        reference.cite_key = "srv2020".to_string();
        reference.title = "Maquetación editorial".to_string();
        reference.authors = vec![crate::references::ReferenceAuthor {
            given: "Ricardo".to_string(),
            family: "Silva".to_string(),
        }];
        reference.year = "2020".to_string();
        reference.publisher = "Editorial Ejemplo".to_string();
        let references = vec![reference];

        // Un capítulo que cita la fuente.
        let mut chapter = OutlineNode::new(NodeKind::Chapter, "Con cita");
        chapter.id = "cap-cita".to_string();
        let outline = Outline {
            version: 1,
            nodes: vec![chapter],
        };

        let mut attrs = serde_json::Map::new();
        attrs.insert("key".to_string(), serde_json::Value::String("srv2020".to_string()));
        let citation = ProseNode {
            node_type: "citation".to_string(),
            attrs,
            ..Default::default()
        };
        let parrafo = ProseNode {
            node_type: "paragraph".to_string(),
            content: vec![
                ProseNode {
                    node_type: "text".to_string(),
                    text: Some("Como se sabe".to_string()),
                    ..Default::default()
                },
                citation,
                ProseNode {
                    node_type: "text".to_string(),
                    text: Some(".".to_string()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let doc = ProseDoc {
            node_type: "doc".to_string(),
            content: vec![parrafo],
        };
        let mut docs = HashMap::new();
        docs.insert("cap-cita".to_string(), doc);

        let (source, warnings) = generate_typst(&project.meta, &outline, &docs, &references).unwrap();
        // La cita en el texto usa el estilo APA por defecto.
        assert!(source.contains("(Silva, 2020)"));
        // La bibliografía final incluye la obra citada.
        assert!(source.contains("Referencias"));
        assert!(source.contains("Silva, R."));
        assert!(warnings.is_empty());

        // Exportación real con cita y bibliografía.
        let pdf = export_pdf(&project.meta, &outline, &docs, &references, &project.root).unwrap();
        assert!(pdf.bytes.starts_with(b"%PDF-"));
        assert!(pdf.page_count > 0);
    }

    #[test]
    fn exporta_la_portada_con_capas_e_imagen_de_fondo() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Libro con portada",
            "Autora",
            "Subtítulo",
            "Sello",
            "es",
            "blanco",
        )
        .unwrap();

        // Una imagen de fondo en assets/.
        let png = base64::engine::general_purpose::STANDARD
            .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==")
            .unwrap();
        let asset = project.import_asset_bytes("portada.png", &png).unwrap();

        let mut meta = project.meta.clone();
        meta.design.cover.background_image = asset.path.clone();
        meta.design.cover.layers = vec![
            CoverLayer {
                id: "l1".to_string(),
                role: CoverLayerRole::Title,
                text: String::new(),
                y_percent: 38.0,
                align: CoverAlign::Center,
                size_pt: 30.0,
                font: String::new(),
                color: String::new(),
                bold: true,
                italic: false,
            },
            CoverLayer {
                id: "l2".to_string(),
                role: CoverLayerRole::Author,
                text: String::new(),
                y_percent: 82.0,
                align: CoverAlign::Center,
                size_pt: 12.0,
                font: String::new(),
                color: String::new(),
                bold: false,
                italic: false,
            },
        ];

        let (source, _) = cover_document(&meta).unwrap();
        assert!(source.contains(&format!("image(\"{}\"", asset.path)));
        assert!(source.contains("Libro con portada"));
        assert!(source.contains("Autora"));

        // Exportación real de la portada a PDF y PNG.
        let pdf = export_cover_pdf(&meta, &project.root).unwrap();
        assert!(pdf.bytes.starts_with(b"%PDF-"));
        assert!(pdf.page_count >= 1);

        let png_bytes = export_cover_png(&meta, &project.root, 1.0).unwrap();
        assert!(png_bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]));
    }
}
