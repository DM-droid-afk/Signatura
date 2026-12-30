//! Exportador a DOCX (WordprocessingML) empaquetado como ZIP.
//!
//! Convierte los documentos ProseMirror del libro en párrafos, títulos, listas,
//! tablas, código y figuras de Word, incrustando las imágenes de `assets/`.

use crate::error::Result;
use crate::export::{collect_cited_keys_public, reference_plain_public};
use crate::model::*;
use crate::references::Reference;
use crate::zip::ZipBuilder;
use std::collections::HashMap;
use std::path::Path;

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Dimensions (px) of an image; only PNG is parsed, the rest use a default.
fn image_dimensions(bytes: &[u8], extension: &str) -> (u32, u32) {
    if extension == "png" && bytes.len() >= 24 {
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if width > 0 && height > 0 {
            return (width, height);
        }
    }
    (480, 360)
}

struct DocxBuilder<'a> {
    root: &'a Path,
    body: String,
    media: Vec<(String, String, Vec<u8>)>, // (rid, filename, bytes)
    image_counter: usize,
    references: &'a [Reference],
    citation_style: crate::citations::CitationStyle,
    numbers: HashMap<String, usize>,
}

impl<'a> DocxBuilder<'a> {
    fn new(
        root: &'a Path,
        references: &'a [Reference],
        citation_style: crate::citations::CitationStyle,
        numbers: HashMap<String, usize>,
    ) -> Self {
        Self {
            root,
            body: String::new(),
            media: Vec::new(),
            image_counter: 0,
            references,
            citation_style,
            numbers,
        }
    }

    fn run(&self, text: &str, bold: bool, italic: bool, strike: bool, code: bool) -> String {
        if text.is_empty() {
            return String::new();
        }
        let mut rpr = String::new();
        if code {
            rpr.push_str("<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\"/>");
        }
        if bold {
            rpr.push_str("<w:b/>");
        }
        if italic {
            rpr.push_str("<w:i/>");
        }
        if strike {
            rpr.push_str("<w:strike/>");
        }
        let rpr = if rpr.is_empty() {
            String::new()
        } else {
            format!("<w:rPr>{rpr}</w:rPr>")
        };
        format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml_escape(text))
    }

    fn runs(&self, nodes: &[ProseNode]) -> String {
        let mut out = String::new();
        for node in nodes {
            match node.node_type.as_str() {
                "text" => {
                    let text = node.text.as_deref().unwrap_or("");
                    let mut bold = false;
                    let mut italic = false;
                    let mut strike = false;
                    let mut code = false;
                    let mut link_href = String::new();
                    for mark in &node.marks {
                        match mark.mark_type.as_str() {
                            "bold" | "strong" => bold = true,
                            "italic" | "em" => italic = true,
                            "strike" => strike = true,
                            "code" => code = true,
                            "link" => link_href = mark.attr_str("href").unwrap_or("").to_string(),
                            _ => {}
                        }
                    }
                    let run = self.run(text, bold, italic, strike, code);
                    if link_href.is_empty() {
                        out.push_str(&run);
                    } else {
                        // Los enlaces se muestran como texto subrayado (sin
                        // relación externa) para mantener el DOCX autocontenido.
                        out.push_str(&format!(
                            "<w:r><w:rPr><w:u w:val=\"single\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                            xml_escape(text)
                        ));
                    }
                }
                "citation" => {
                    let key = node.attr_str("key").unwrap_or("");
                    let text = match self.references.iter().find(|r| r.cite_key == key) {
                        Some(reference) => {
                            let number = self.numbers.get(key).copied();
                            crate::citations::in_text_citation(self.citation_style, reference, number)
                        }
                        None if key.is_empty() => String::new(),
                        None => format!("[{key}]"),
                    };
                    out.push_str(&self.run(&text, false, false, false, false));
                }
                "noteReference" => {
                    let body = node.attr_str("body").unwrap_or("");
                    out.push_str(&self.run(&format!("[{body}]"), false, true, false, false));
                }
                "hardBreak" => out.push_str("<w:r><w:br/></w:r>"),
                _ => {
                    if let Some(text) = &node.text {
                        out.push_str(&self.run(text, false, false, false, false));
                    } else if !node.content.is_empty() {
                        out.push_str(&self.runs(&node.content));
                    }
                }
            }
        }
        out
    }

    fn paragraph(&self, runs: &str, style: Option<&str>, indent: Option<u32>) -> String {
        let mut ppr = String::new();
        if let Some(style) = style {
            ppr.push_str(&format!("<w:pStyle w:val=\"{style}\"/>"));
        }
        if let Some(indent) = indent {
            ppr.push_str(&format!("<w:ind w:left=\"{indent}\"/>"));
        }
        let ppr = if ppr.is_empty() {
            String::new()
        } else {
            format!("<w:pPr>{ppr}</w:pPr>")
        };
        format!("<w:p>{ppr}{runs}</w:p>")
    }

    fn heading(&self, level: u64, text: &str) -> String {
        // Formato directo (negrita + tamaño) para no requerir styles.xml.
        let size = match level {
            1 => 32,
            2 => 28,
            _ => 24,
        };
        let run = format!(
            "<w:r><w:rPr><w:b/><w:sz w:val=\"{size}\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
            xml_escape(text)
        );
        self.paragraph(&run, None, None)
    }

    fn image(&mut self, node: &ProseNode) -> String {
        let src = node.attr_str("src").unwrap_or("").trim();
        if src.is_empty() {
            return String::new();
        }
        let path = self.root.join(src.replace('\\', "/"));
        let Ok(bytes) = std::fs::read(&path) else {
            // Imagen ausente: la dejamos como nota textual.
            let alt = node.attr_str("alt").unwrap_or("imagen");
            return self.paragraph(&self.run(&format!("[imagen: {alt}]"), false, true, false, false), None, None);
        };
        let extension = Path::new(src)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_lowercase();
        self.image_counter += 1;
        let rid = format!("rId{}", 100 + self.image_counter);
        let filename = format!("image{}.{}", self.image_counter, extension);
        self.media.push((rid.clone(), filename, bytes.clone()));

        let (width, height) = image_dimensions(&bytes, &extension);
        // Escalamos para que el lado mayor no pase ~450 px (EMU: 9525/px).
        let scale = if width.max(height) > 450 {
            450.0 / width.max(height) as f64
        } else {
            1.0
        };
        let cx = ((width as f64) * scale) as u32 * 9525;
        let cy = ((height as f64) * scale) as u32 * 9525;
        let doc_pr = self.image_counter;
        let drawing = format!(
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{doc_pr}\" name=\"Imagen {doc_pr}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{doc_pr}\" name=\"Imagen {doc_pr}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
        );
        let mut out = format!("<w:p>{drawing}</w:p>");
        let caption = node.attr_str("caption").unwrap_or("").trim();
        if !caption.is_empty() {
            out.push_str(&self.paragraph(
                &self.run(caption, false, true, false, false),
                None,
                None,
            ));
        }
        out
    }

    fn table(&mut self, node: &ProseNode) -> String {
        let rows: Vec<&ProseNode> = node
            .content
            .iter()
            .filter(|child| child.node_type == "tableRow")
            .collect();
        if rows.is_empty() {
            return String::new();
        }
        let mut tbl = String::from(
            "<w:tbl><w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\"/><w:left w:val=\"single\" w:sz=\"4\"/><w:bottom w:val=\"single\" w:sz=\"4\"/><w:right w:val=\"single\" w:sz=\"4\"/><w:insideH w:val=\"single\" w:sz=\"4\"/><w:insideV w:val=\"single\" w:sz=\"4\"/></w:tblBorders></w:tblPr>",
        );
        for row in rows {
            tbl.push_str("<w:tr>");
            for cell in &row.content {
                let mut inner = String::new();
                self.blocks(&cell.content, &mut inner);
                tbl.push_str(&format!("<w:tc><w:tcPr><w:tcW w:w=\"0\" w:type=\"auto\"/></w:tcPr>{inner}</w:tc>"));
            }
            tbl.push_str("</w:tr>");
        }
        tbl.push_str("</w:tbl>");
        tbl
    }

    fn blocks(&mut self, nodes: &[ProseNode], out: &mut String) {
        for node in nodes {
            match node.node_type.as_str() {
                "paragraph" => {
                    let runs = self.runs(&node.content);
                    if !runs.is_empty() {
                        out.push_str(&self.paragraph(&runs, None, None));
                    }
                }
                "heading" => {
                    let level = node.attr_u64("level").unwrap_or(1).clamp(1, 3);
                    let text = crate::export::collect_plain_text_public(&node.content);
                    out.push_str(&self.heading(level, &text));
                }
                "blockquote" => {
                    let mut inner = String::new();
                    self.blocks(&node.content, &mut inner);
                    out.push_str(&format!(
                        "<w:p><w:pPr><w:ind w:left=\"720\"/><w:pBdr><w:left w:val=\"single\" w:sz=\"12\" w:space=\"4\" w:color=\"999999\"/></w:pBdr></w:pPr>{inner}</w:p>"
                    ));
                }
                "bulletList" | "orderedList" => {
                    let ordered = node.node_type == "orderedList";
                    let start = node.attr_u64("start").unwrap_or(1).max(1);
                    let mut index = start as usize;
                    for child in &node.content {
                        if child.node_type != "listItem" {
                            continue;
                        }
                        let marker = if ordered {
                            format!("{index}. ")
                        } else {
                            "• ".to_string()
                        };
                        let mut text = String::new();
                        for inner in &child.content {
                            if inner.node_type == "paragraph" {
                                text.push_str(&self.runs(&inner.content));
                            }
                        }
                        let prefix = self.run(&marker, false, false, false, false);
                        out.push_str(&self.paragraph(&format!("{prefix}{text}"), None, Some(720)));
                        index += 1;
                    }
                }
                "codeBlock" => {
                    let code = crate::export::collect_plain_text_public(&node.content);
                    for line in code.lines() {
                        out.push_str(&self.paragraph(&self.run(line, false, false, false, true), None, Some(360)));
                    }
                }
                "horizontalRule" => {
                    out.push_str(
                        "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"999999\"/></w:pBdr></w:pPr></w:p>",
                    );
                }
                "table" => out.push_str(&self.table(node)),
                "image" => out.push_str(&self.image(node)),
                _ => {
                    if !node.content.is_empty() {
                        self.blocks(&node.content, out);
                    }
                }
            }
        }
    }

    fn walk(&mut self, nodes: &[OutlineNode], documents: &HashMap<String, ProseDoc>) {
        for node in nodes {
            if !node.include_in_export {
                continue;
            }
            match node.kind {
                NodeKind::Cover | NodeKind::Toc => {}
                NodeKind::Part => {
                    self.body.push_str(&self.heading(1, &node.ui_title()));
                }
                _ => {
                    if node.kind.has_document() {
                        let title = node.title.trim();
                        if !title.is_empty() || node.kind != NodeKind::Scene {
                            let heading = if title.is_empty() {
                                node.kind.label().to_string()
                            } else {
                                title.to_string()
                            };
                            self.body.push_str(&self.heading(1, &heading));
                        }
                        if let Some(doc) = documents.get(&node.id) {
                            let mut content = String::new();
                            self.blocks(&doc.content, &mut content);
                            self.body.push_str(&content);
                        }
                    }
                }
            }
            self.walk(&node.children, documents);
        }
    }
}

/// Exporta el libro a DOCX y devuelve los bytes del archivo.
pub fn export_docx(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
    root: &Path,
) -> Result<Vec<u8>> {
    crate::export::ensure_exportable(outline)?;
    let cited = collect_cited_keys_public(outline, documents);
    let numbers: HashMap<String, usize> = cited
        .iter()
        .enumerate()
        .map(|(index, key)| (key.clone(), index + 1))
        .collect();

    let mut builder = DocxBuilder::new(
        root,
        references,
        meta.design.citations.style,
        numbers,
    );

    // Portada: título, autor y datos del libro.
    builder.body.push_str(&builder.heading(1, meta.book.title.trim()));
    if !meta.book.subtitle.trim().is_empty() {
        builder
            .body
            .push_str(&builder.paragraph(&builder.run(meta.book.subtitle.trim(), false, true, false, false), None, None));
    }
    builder
        .body
        .push_str(&builder.paragraph(&builder.run(meta.book.author.trim(), false, false, false, false), None, None));
    builder.body.push_str("<w:p/>");

    builder.walk(&outline.nodes, documents);

    // Notas y bibliografía al final.
    let mut footnotes: Vec<String> = Vec::new();
    collect_note_bodies(&outline.nodes, documents, &mut footnotes);
    if !footnotes.is_empty() {
        builder.body.push_str(&builder.heading(1, "Notas"));
        for (index, body) in footnotes.iter().enumerate() {
            builder.body.push_str(&builder.paragraph(
                &builder.run(&format!("{}. {body}", index + 1), false, false, false, false),
                None,
                None,
            ));
        }
    }
    if !cited.is_empty() {
        builder
            .body
            .push_str(&builder.heading(1, meta.design.citations.style.bibliography_title()));
        for key in &cited {
            if let Some(reference) = references.iter().find(|r| r.cite_key == *key) {
                builder.body.push_str(&builder.paragraph(
                    &builder.run(&reference_plain_public(reference), false, false, false, false),
                    None,
                    None,
                ));
            }
        }
    }

    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"><w:body>{}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\"/></w:sectPr></w:body></w:document>",
        builder.body
    );

    // Empaquetado ZIP.
    let mut zip = ZipBuilder::new();
    zip.add("[Content_Types].xml", content_types(&builder.media).into_bytes());
    zip.add("_rels/.rels", ROOT_RELS.as_bytes().to_vec());
    zip.add("word/document.xml", document.into_bytes());
    zip.add("word/_rels/document.xml.rels", document_rels(&builder.media).into_bytes());
    zip.add("docProps/core.xml", core_properties(meta).into_bytes());
    for (rid, filename, bytes) in &builder.media {
        zip.add(&format!("word/media/{filename}"), bytes.clone());
        let _ = rid;
    }
    Ok(zip.finish())
}

fn collect_note_bodies(nodes: &[OutlineNode], documents: &HashMap<String, ProseDoc>, out: &mut Vec<String>) {
    fn rec(nodes: &[ProseNode], out: &mut Vec<String>) {
        for node in nodes {
            if node.node_type == "noteReference" {
                let body = node.attr_str("body").unwrap_or("").trim().to_string();
                if !body.is_empty() {
                    out.push(body);
                }
            }
            if !node.content.is_empty() {
                rec(&node.content, out);
            }
        }
    }
    fn walk(nodes: &[OutlineNode], documents: &HashMap<String, ProseDoc>, out: &mut Vec<String>) {
        for node in nodes {
            if !node.include_in_export {
                continue;
            }
            if let Some(doc) = documents.get(&node.id) {
                rec(&doc.content, out);
            }
            walk(&node.children, documents, out);
        }
    }
    walk(nodes, documents, out);
}

fn content_types(media: &[(String, String, Vec<u8>)]) -> String {
    let mut defaults = String::new();
    let mut seen: Vec<&str> = Vec::new();
    for (_, filename, _) in media {
        let ext = Path::new(filename).extension().and_then(|e| e.to_str()).unwrap_or("");
        if !ext.is_empty() && !seen.contains(&ext) {
            seen.push(ext);
            let mime = match ext {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "webp" => "image/webp",
                "svg" => "image/svg+xml",
                _ => "application/octet-stream",
            };
            defaults.push_str(&format!(
                "<Default Extension=\"{ext}\" ContentType=\"{mime}\"/>"
            ));
        }
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>{defaults}<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>"
    )
}

const ROOT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>";

fn document_rels(media: &[(String, String, Vec<u8>)]) -> String {
    let mut rels = String::new();
    for (rid, filename, _) in media {
        rels.push_str(&format!(
            "<Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/{filename}\"/>"
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{rels}</Relationships>"
    )
}

fn core_properties(meta: &ProjectFile) -> String {
    let modified = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator><cp:lastModifiedBy>{}</cp:lastModifiedBy><dcterms:modified xsi:type=\"dcterms:W3CDTF\">{}</dcterms:modified></cp:coreProperties>",
        xml_escape(meta.book.title.trim()),
        xml_escape(meta.book.author.trim()),
        xml_escape(meta.book.author.trim()),
        modified
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exporta_docx_con_estructura_esperada() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Libro DOCX",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();

        let mut chapter = OutlineNode::new(NodeKind::Chapter, "Capítulo uno");
        chapter.id = "cap1".to_string();
        let outline = Outline {
            version: 1,
            nodes: vec![chapter],
        };
        let doc = ProseDoc {
            node_type: "doc".to_string(),
            content: vec![ProseNode::paragraph("Un párrafo de prueba con **énfasis**.")],
        };
        let mut docs = HashMap::new();
        docs.insert("cap1".to_string(), doc);

        let docx = export_docx(&project.meta, &outline, &docs, &[], &project.root).unwrap();
        assert_eq!(&docx[0..4], &[0x50, 0x4b, 0x03, 0x04]);

        let entries = crate::zip::list_entries(&docx);
        for expected in [
            "[Content_Types].xml",
            "_rels/.rels",
            "word/document.xml",
            "word/_rels/document.xml.rels",
            "docProps/core.xml",
        ] {
            assert!(
                entries.iter().any(|entry| entry == expected),
                "falta {expected} en {entries:?}"
            );
        }
    }

    #[test]
    fn incrusta_imagenes_en_el_docx() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Libro DOCX img",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();

        let png = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
        )
        .unwrap();
        let asset = project.import_asset_bytes("figura.png", &png).unwrap();

        let mut chapter = OutlineNode::new(NodeKind::Chapter, "Con figura");
        chapter.id = "cap1".to_string();
        let outline = Outline {
            version: 1,
            nodes: vec![chapter],
        };
        let mut attrs = serde_json::Map::new();
        attrs.insert("src".to_string(), serde_json::Value::String(asset.path.clone()));
        let image = ProseNode {
            node_type: "image".to_string(),
            attrs,
            ..Default::default()
        };
        let doc = ProseDoc {
            node_type: "doc".to_string(),
            content: vec![image],
        };
        let mut docs = HashMap::new();
        docs.insert("cap1".to_string(), doc);

        let docx = export_docx(&project.meta, &outline, &docs, &[], &project.root).unwrap();
        let entries = crate::zip::list_entries(&docx);
        assert!(
            entries.iter().any(|entry| entry.starts_with("word/media/")),
            "sin imágenes embebidas en {entries:?}"
        );
    }
}
