//! Exportadores a formatos abiertos que no dependen de Typst: Markdown y HTML.
//!
//! Recorren los documentos ProseMirror del libro y los convierten directamente,
/// incluyendo citas (con su bibliografía) y notas como notas de Markdown/HTML.

use crate::citations::{in_text_citation, CitationStyle};
use crate::error::{CoreError, Result};
use crate::model::*;
use crate::references::Reference;
use crate::render::collect_cited_keys;
use crate::zip::ZipBuilder;
use std::collections::HashMap;

/// Contexto compartido durante la conversión de un libro.
struct ConvertCtx<'a> {
    references: &'a [Reference],
    style: CitationStyle,
    numbers: HashMap<String, usize>,
    footnote_counter: usize,
    endnote_counter: usize,
    footnotes: Vec<(String, String)>,
    endnotes: Vec<(String, String)>,
}

impl<'a> ConvertCtx<'a> {
    fn new(
        references: &'a [Reference],
        style: CitationStyle,
        outline: &Outline,
        documents: &HashMap<String, ProseDoc>,
    ) -> Self {
        let cited = collect_cited_keys(outline, documents);
        let numbers = cited
            .iter()
            .enumerate()
            .map(|(index, key)| (key.clone(), index + 1))
            .collect();
        Self {
            references,
            style,
            numbers,
            footnote_counter: 0,
            endnote_counter: 0,
            footnotes: Vec::new(),
            endnotes: Vec::new(),
        }
    }

    fn citation_text(&self, key: &str) -> String {
        match self.references.iter().find(|r| r.cite_key == key) {
            Some(reference) => {
                let number = self.numbers.get(key).copied();
                in_text_citation(self.style, reference, number)
            }
            None if key.is_empty() => String::new(),
            None => format!("[{key}]"),
        }
    }
}

/// Texto plano breve de una fuente para la bibliografía de Markdown/HTML.
fn reference_plain(reference: &Reference) -> String {
    let authors = reference
        .authors
        .iter()
        .map(|author| {
            if author.given.trim().is_empty() {
                author.family.clone()
            } else {
                format!("{}, {}", author.family, author.given)
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let mut parts: Vec<String> = Vec::new();
    if !authors.is_empty() {
        let year = if reference.year.trim().is_empty() {
            String::new()
        } else {
            format!(" ({})", reference.year.trim())
        };
        parts.push(format!("{authors}{year}"));
    }
    if !reference.title.trim().is_empty() {
        parts.push(reference.title.trim().to_string());
    }
    let source = if !reference.journal.trim().is_empty() {
        reference.journal.trim()
    } else {
        reference.publisher.trim()
    };
    if !source.is_empty() {
        parts.push(source.to_string());
    }
    if parts.is_empty() {
        return String::new();
    }
    format!("{}.", parts.join(". "))
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------

fn md_inline(nodes: &[ProseNode], ctx: &mut ConvertCtx) -> String {
    let mut out = String::new();
    for node in nodes {
        match node.node_type.as_str() {
            "text" => {
                let text = node.text.as_deref().unwrap_or("");
                let is_code = node.marks.iter().any(|m| m.mark_type == "code");
                let mut rendered = if is_code {
                    format!("`{text}`")
                } else {
                    text.to_string()
                };
                for mark in &node.marks {
                    rendered = match mark.mark_type.as_str() {
                        "bold" | "strong" => format!("**{rendered}**"),
                        "italic" | "em" => format!("*{rendered}*"),
                        "strike" => format!("~~{rendered}~~"),
                        "code" => rendered,
                        "link" => {
                            let href = mark.attr_str("href").unwrap_or("");
                            if href.is_empty() {
                                rendered
                            } else {
                                format!("[{rendered}]({href})")
                            }
                        }
                        _ => rendered,
                    };
                }
                out.push_str(&rendered);
            }
            "citation" => out.push_str(&ctx.citation_text(node.attr_str("key").unwrap_or(""))),
            "noteReference" => {
                let kind = node.attr_str("kind").unwrap_or("footnote");
                let body = node.attr_str("body").unwrap_or("");
                if kind == "endnote" {
                    ctx.endnote_counter += 1;
                    let label = format!("en{}", ctx.endnote_counter);
                    out.push_str(&format!("[^{label}]"));
                    ctx.endnotes.push((label, body.to_string()));
                } else {
                    ctx.footnote_counter += 1;
                    let label = format!("fn{}", ctx.footnote_counter);
                    out.push_str(&format!("[^{label}]"));
                    ctx.footnotes.push((label, body.to_string()));
                }
            }
            "hardBreak" => out.push_str("  \n"),
            _ => {
                if let Some(text) = &node.text {
                    out.push_str(text);
                } else if !node.content.is_empty() {
                    out.push_str(&md_inline(&node.content, ctx));
                }
            }
        }
    }
    out
}

fn md_list_item(item: &ProseNode, ctx: &mut ConvertCtx, marker: &str, indent: &str) -> String {
    let mut inner = String::new();
    for child in &item.content {
        match child.node_type.as_str() {
            "paragraph" => {
                let text = md_inline(&child.content, ctx);
                if !inner.is_empty() {
                    inner.push('\n');
                }
                inner.push_str(&text);
            }
            "bulletList" => inner.push_str(&md_list(child, ctx, indent)),
            "orderedList" => inner.push_str(&md_list(child, ctx, indent)),
            _ => {}
        }
    }
    format!("{marker}{inner}\n")
}

fn md_list(list: &ProseNode, ctx: &mut ConvertCtx, indent: &str) -> String {
    let ordered = list.node_type == "orderedList";
    let start = list.attr_u64("start").unwrap_or(1).max(1) as usize;
    let mut out = String::new();
    let mut index = start;
    for child in &list.content {
        if child.node_type != "listItem" {
            continue;
        }
        let marker = if ordered {
            format!("{index}. ")
        } else {
            "- ".to_string()
        };
        out.push_str(&md_list_item(child, ctx, &marker, indent));
        index += 1;
    }
    out
}

fn md_table(node: &ProseNode, ctx: &mut ConvertCtx) -> String {
    let rows: Vec<&ProseNode> = node
        .content
        .iter()
        .filter(|child| child.node_type == "tableRow")
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    let columns = rows.iter().map(|row| row.content.len()).max().unwrap_or(1);
    let mut out = String::new();
    for (row_index, row) in rows.iter().enumerate() {
        out.push('|');
        for column in 0..columns {
            let cell = row.content.get(column);
            let text = match cell {
                Some(cell) => {
                    let mut inner = String::new();
                    md_blocks(&cell.content, &mut inner, ctx);
                    inner.trim().replace('\n', " ")
                }
                None => String::new(),
            };
            out.push_str(&format!(" {} |", text));
        }
        out.push('\n');
        if row_index == 0 {
            out.push_str(&format!("{}|", " --- |".repeat(columns)));
            out.push('\n');
        }
    }
    out.push('\n');
    out
}

fn md_blocks(nodes: &[ProseNode], out: &mut String, ctx: &mut ConvertCtx) {
    for node in nodes {
        match node.node_type.as_str() {
            "paragraph" => {
                let inline = md_inline(&node.content, ctx);
                if !inline.trim().is_empty() {
                    out.push_str(&inline);
                    out.push_str("\n\n");
                }
            }
            "heading" => {
                let level = node.attr_u64("level").unwrap_or(1).clamp(1, 3) as usize;
                let inline = md_inline(&node.content, ctx);
                if !inline.trim().is_empty() {
                    out.push_str(&format!("{} {}\n\n", "#".repeat(level + 2), inline));
                }
            }
            "blockquote" => {
                let mut inner = String::new();
                md_blocks(&node.content, &mut inner, ctx);
                for line in inner.trim().lines() {
                    out.push_str(&format!("> {line}\n"));
                }
                out.push('\n');
            }
            "bulletList" | "orderedList" => {
                out.push_str(&md_list(node, ctx, ""));
                out.push('\n');
            }
            "codeBlock" => {
                let code = collect_plain_text(&node.content);
                let lang = node.attr_str("language").unwrap_or("").trim();
                out.push_str(&format!("```{lang}\n{code}\n```\n\n"));
            }
            "horizontalRule" => out.push_str("---\n\n"),
            "table" => out.push_str(&md_table(node, ctx)),
            "image" => {
                let src = node.attr_str("src").unwrap_or("");
                let alt = node.attr_str("alt").unwrap_or("");
                let caption = node.attr_str("caption").unwrap_or("");
                out.push_str(&format!("![{alt}]({src})\n\n"));
                if !caption.trim().is_empty() {
                    out.push_str(&format!("*{}\n\n", caption.trim()));
                }
            }
            _ => {
                if !node.content.is_empty() {
                    md_blocks(&node.content, out, ctx);
                }
            }
        }
    }
}

fn collect_plain_text(nodes: &[ProseNode]) -> String {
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

fn md_walk(
    nodes: &[OutlineNode],
    documents: &HashMap<String, ProseDoc>,
    out: &mut String,
    ctx: &mut ConvertCtx,
) {
    for node in nodes {
        if !node.include_in_export {
            continue;
        }
        match node.kind {
            NodeKind::Cover | NodeKind::Toc => {}
            NodeKind::Part => {
                out.push_str(&format!("## {}\n\n", node.ui_title()));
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
                        out.push_str(&format!("## {heading}\n\n"));
                    }
                    if let Some(doc) = documents.get(&node.id) {
                        md_blocks(&doc.content, out, ctx);
                    }
                }
            }
        }
        md_walk(&node.children, documents, out, ctx);
    }
}

/// Exporta el libro a Markdown.
pub fn export_markdown(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
) -> Result<String> {
    let mut ctx = ConvertCtx::new(references, meta.design.citations.style, outline, documents);
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", meta.book.title.trim()));
    if !meta.book.subtitle.trim().is_empty() {
        out.push_str(&format!("### {}\n\n", meta.book.subtitle.trim()));
    }
    out.push_str(&format!("*{}*\n\n", meta.book.author.trim()));

    md_walk(&outline.nodes, documents, &mut out, &mut ctx);

    if !ctx.footnotes.is_empty() || !ctx.endnotes.is_empty() {
        out.push_str("---\n\n");
        for (label, body) in &ctx.footnotes {
            out.push_str(&format!("[^{label}]: {}\n\n", body.trim()));
        }
        for (label, body) in &ctx.endnotes {
            out.push_str(&format!("[^{label}]: {}\n\n", body.trim()));
        }
    }

    append_bibliography_markdown(&mut out, outline, documents, references, ctx.style);
    Ok(out)
}

fn append_bibliography_markdown(
    out: &mut String,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
    style: CitationStyle,
) {
    let cited = collect_cited_keys(outline, documents);
    if cited.is_empty() {
        return;
    }
    out.push_str(&format!("## {}\n\n", style.bibliography_title()));
    for key in &cited {
        if let Some(reference) = references.iter().find(|r| r.cite_key == *key) {
            out.push_str(&format!("- {}\n", reference_plain(reference)));
        }
    }
    out.push('\n');
}

// ---------------------------------------------------------------------------
// HTML
// ---------------------------------------------------------------------------

fn html_inline(nodes: &[ProseNode], ctx: &mut ConvertCtx) -> String {
    let mut out = String::new();
    for node in nodes {
        match node.node_type.as_str() {
            "text" => {
                let text = escape_html(node.text.as_deref().unwrap_or(""));
                let is_code = node.marks.iter().any(|m| m.mark_type == "code");
                let mut rendered = if is_code {
                    format!("<code>{text}</code>")
                } else {
                    text
                };
                for mark in &node.marks {
                    rendered = match mark.mark_type.as_str() {
                        "bold" | "strong" => format!("<strong>{rendered}</strong>"),
                        "italic" | "em" => format!("<em>{rendered}</em>"),
                        "strike" => format!("<del>{rendered}</del>"),
                        "code" => rendered,
                        "link" => {
                            let href = mark.attr_str("href").unwrap_or("");
                            if href.is_empty() {
                                rendered
                            } else {
                                format!(
                                    "<a href=\"{}\" rel=\"noopener\">{rendered}</a>",
                                    escape_html(href)
                                )
                            }
                        }
                        _ => rendered,
                    };
                }
                out.push_str(&rendered);
            }
            "citation" => {
                let text = escape_html(&ctx.citation_text(node.attr_str("key").unwrap_or("")));
                out.push_str(&format!("<span class=\"citation\">{text}</span>"));
            }
            "noteReference" => {
                let kind = node.attr_str("kind").unwrap_or("footnote");
                let body = escape_html(node.attr_str("body").unwrap_or(""));
                if kind == "endnote" {
                    ctx.endnote_counter += 1;
                    let label = format!("en{}", ctx.endnote_counter);
                    out.push_str(&format!(
                        "<sup class=\"note\" id=\"note-{label}\"><a href=\"#noteend-{label}\">{}</a></sup>",
                        ctx.endnote_counter
                    ));
                    ctx.endnotes.push((label, body));
                } else {
                    ctx.footnote_counter += 1;
                    let label = format!("fn{}", ctx.footnote_counter);
                    out.push_str(&format!(
                        "<sup class=\"note\" id=\"note-{label}\"><a href=\"#foot-{label}\">{}</a></sup>",
                        ctx.footnote_counter
                    ));
                    ctx.footnotes.push((label, body));
                }
            }
            "hardBreak" => out.push_str("<br />"),
            _ => {
                if let Some(text) = &node.text {
                    out.push_str(&escape_html(text));
                } else if !node.content.is_empty() {
                    out.push_str(&html_inline(&node.content, ctx));
                }
            }
        }
    }
    out
}

fn html_list(list: &ProseNode, ctx: &mut ConvertCtx) -> String {
    let tag = if list.node_type == "orderedList" {
        "ol"
    } else {
        "ul"
    };
    let mut out = format!("<{tag}>");
    for child in &list.content {
        if child.node_type != "listItem" {
            continue;
        }
        out.push_str("<li>");
        for inner in &child.content {
            match inner.node_type.as_str() {
                "paragraph" => out.push_str(&html_inline(&inner.content, ctx)),
                "bulletList" | "orderedList" => out.push_str(&html_list(inner, ctx)),
                _ => {}
            }
        }
        out.push_str("</li>");
    }
    out.push_str(&format!("</{tag}>"));
    out
}

fn html_table(node: &ProseNode, ctx: &mut ConvertCtx) -> String {
    let mut out = String::from("<table>");
    for row in &node.content {
        if row.node_type != "tableRow" {
            continue;
        }
        out.push_str("<tr>");
        for cell in &row.content {
            let tag = if cell.node_type == "tableHeader" {
                "th"
            } else {
                "td"
            };
            let mut inner = String::new();
            html_blocks(&cell.content, &mut inner, ctx);
            out.push_str(&format!("<{tag}>{inner}</{tag}>"));
        }
        out.push_str("</tr>");
    }
    out.push_str("</table>");
    out
}

fn html_blocks(nodes: &[ProseNode], out: &mut String, ctx: &mut ConvertCtx) {
    for node in nodes {
        match node.node_type.as_str() {
            "paragraph" => {
                let inline = html_inline(&node.content, ctx);
                if !inline.trim().is_empty() {
                    out.push_str(&format!("<p>{inline}</p>"));
                }
            }
            "heading" => {
                let level = node.attr_u64("level").unwrap_or(1).clamp(1, 3) as usize;
                let inline = html_inline(&node.content, ctx);
                if !inline.trim().is_empty() {
                    out.push_str(&format!("<h{level}>{inline}</h{level}>"));
                }
            }
            "blockquote" => {
                let mut inner = String::new();
                html_blocks(&node.content, &mut inner, ctx);
                out.push_str(&format!("<blockquote>{inner}</blockquote>"));
            }
            "bulletList" | "orderedList" => out.push_str(&html_list(node, ctx)),
            "codeBlock" => {
                let code = escape_html(&collect_plain_text(&node.content));
                out.push_str(&format!("<pre><code>{code}</code></pre>"));
            }
            "horizontalRule" => out.push_str("<hr />"),
            "table" => out.push_str(&html_table(node, ctx)),
            "image" => {
                let src = escape_html(node.attr_str("src").unwrap_or(""));
                let alt = escape_html(node.attr_str("alt").unwrap_or(""));
                let caption = node.attr_str("caption").unwrap_or("");
                out.push_str(&format!("<figure><img src=\"{src}\" alt=\"{alt}\" />"));
                if !caption.trim().is_empty() {
                    out.push_str(&format!(
                        "<figcaption>{}</figcaption>",
                        escape_html(caption.trim())
                    ));
                }
                out.push_str("</figure>");
            }
            _ => {
                if !node.content.is_empty() {
                    html_blocks(&node.content, out, ctx);
                }
            }
        }
    }
}

/// Devuelve el HTML de una lista de nodos del árbol (secciones anidadas).
fn html_subtree(
    nodes: &[OutlineNode],
    documents: &HashMap<String, ProseDoc>,
    ctx: &mut ConvertCtx,
) -> String {
    let mut out = String::new();
    for node in nodes {
        if !node.include_in_export {
            continue;
        }
        match node.kind {
            NodeKind::Cover | NodeKind::Toc => {}
            NodeKind::Part => {
                out.push_str(&format!(
                    "<section class=\"part\"><h2>{}</h2></section>",
                    escape_html(&node.ui_title())
                ));
            }
            _ => {
                if node.kind.has_document() {
                    let title = node.title.trim();
                    out.push_str(&format!("<section class=\"{}\" id=\"sec-{}\">", node_kind_class(node.kind), escape_html(&node.id)));
                    if !title.is_empty() || node.kind != NodeKind::Scene {
                        let heading = if title.is_empty() {
                            node.kind.label().to_string()
                        } else {
                            title.to_string()
                        };
                        out.push_str(&format!("<h2>{}</h2>", escape_html(&heading)));
                    }
                    if let Some(doc) = documents.get(&node.id) {
                        html_blocks(&doc.content, &mut out, ctx);
                    }
                    out.push_str("</section>");
                }
            }
        }
        out.push_str(&html_subtree(&node.children, documents, ctx));
    }
    out
}

fn node_kind_class(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Part => "part",
        NodeKind::Chapter => "chapter",
        NodeKind::Scene => "scene",
        NodeKind::Appendix => "appendix",
        NodeKind::Cover => "cover",
        NodeKind::Copyright => "copyright",
        NodeKind::Dedication => "dedication",
        NodeKind::Epigraph => "epigraph",
        NodeKind::Preface => "preface",
        NodeKind::Toc => "toc",
    }
}

/// Construye el cuerpo HTML del libro (cabecera, secciones, notas y
/// bibliografía). Lo reutilizan el HTML autocontenido y el EPUB.
fn build_html_body(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
) -> Result<String> {
    let mut ctx = ConvertCtx::new(references, meta.design.citations.style, outline, documents);
    let mut body = String::new();
    body.push_str(&format!(
        "<header><h1>{}</h1>",
        escape_html(meta.book.title.trim())
    ));
    if !meta.book.subtitle.trim().is_empty() {
        body.push_str(&format!("<p class=\"subtitle\">{}</p>", escape_html(meta.book.subtitle.trim())));
    }
    body.push_str(&format!("<p class=\"author\">{}</p></header>", escape_html(meta.book.author.trim())));

    body.push_str(&html_subtree(&outline.nodes, documents, &mut ctx));

    if !ctx.footnotes.is_empty() {
        body.push_str("<section class=\"footnotes\"><h2>Notas</h2><ol>");
        for (label, text) in &ctx.footnotes {
            body.push_str(&format!(
                "<li id=\"foot-{label}\">{text} <a href=\"#note-{label}\">↩</a></li>"
            ));
        }
        body.push_str("</ol></section>");
    }
    if !ctx.endnotes.is_empty() {
        body.push_str("<section class=\"endnotes\"><h2>Notas finales</h2><ol>");
        for (label, text) in &ctx.endnotes {
            body.push_str(&format!(
                "<li id=\"noteend-{label}\">{text} <a href=\"#note-{label}\">↩</a></li>"
            ));
        }
        body.push_str("</ol></section>");
    }

    let cited = collect_cited_keys(outline, documents);
    if !cited.is_empty() {
        body.push_str(&format!(
            "<section class=\"bibliography\"><h2>{}</h2><ol>",
            escape_html(ctx.style.bibliography_title())
        ));
        for key in &cited {
            if let Some(reference) = references.iter().find(|r| r.cite_key == *key) {
                body.push_str(&format!("<li>{}</li>", escape_html(&reference_plain(reference))));
            }
        }
        body.push_str("</ol></section>");
    }
    Ok(body)
}

/// Hoja de estilo compartida por el HTML autocontenido y el EPUB.
const HTML_STYLE: &str = "body{font-family:Georgia,serif;max-width:44rem;margin:2rem auto;padding:0 1rem;line-height:1.6;color:#222}\nh1,h2,h3{line-height:1.2}\n.subtitle{font-style:italic;color:#555}\n.author{letter-spacing:.08em;text-transform:uppercase;color:#555}\nblockquote{border-left:3px solid #999;margin-left:0;padding-left:1rem;color:#444;font-style:italic}\ntable{border-collapse:collapse;width:100%}\ntd,th{border:1px solid #ccc;padding:.35rem .5rem}\nfigure{margin:1.5rem 0;text-align:center}\nfigcaption{font-size:.9rem;color:#555;margin-top:.4rem}\nsup.note a{text-decoration:none}\n.citation{white-space:nowrap}\n.footnotes,.endnotes,.bibliography{margin-top:2.5rem;font-size:.95rem}";

/// Exporta el libro a un documento HTML completo y autocontenido.
pub fn export_html(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
) -> Result<String> {
    let body = build_html_body(meta, outline, documents, references)?;
    let lang = if meta.book.language.trim().is_empty() {
        "es"
    } else {
        meta.book.language.trim()
    };
    let title = escape_html(meta.book.title.trim());
    let mut out = String::new();
    out.push_str(&format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>\n{HTML_STYLE}\n</style>\n</head>\n<body>\n"
    ));
    out.push_str(&body);
    out.push_str("\n</body>\n</html>\n");
    Ok(out)
}

// ---------------------------------------------------------------------------
// EPUB 3
// ---------------------------------------------------------------------------

fn container_xml() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n  <rootfiles>\n    <rootfile full-path=\"content.opf\" media-type=\"application/oebps-package+xml\"/>\n  </rootfiles>\n</container>\n".to_string()
}

fn xhtml_document(lang: &str, title: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"{lang}\">\n<head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/></head>\n<body>\n{body}\n</body>\n</html>\n",
        escape_html(title)
    )
}

fn title_page(meta: &ProjectFile) -> String {
    let mut s = String::from("<section class=\"title-page\">");
    s.push_str(&format!("<h1>{}</h1>", escape_html(meta.book.title.trim())));
    if !meta.book.subtitle.trim().is_empty() {
        s.push_str(&format!(
            "<p class=\"subtitle\">{}</p>",
            escape_html(meta.book.subtitle.trim())
        ));
    }
    s.push_str(&format!("<p class=\"author\">{}</p>", escape_html(meta.book.author.trim())));
    if !meta.book.publisher.trim().is_empty() {
        s.push_str(&format!("<p>{}</p>", escape_html(meta.book.publisher.trim())));
    }
    if meta.book.year > 0 {
        s.push_str(&format!("<p>{}</p>", meta.book.year));
    }
    s.push_str("</section>");
    s
}

fn nav_document(lang: &str, book_title: &str, entries: &[(String, String)]) -> String {
    let mut items = String::new();
    for (id, label) in entries {
        items.push_str(&format!(
            "<li><a href=\"content.xhtml#{id}\">{}</a></li>",
            escape_html(label)
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"{lang}\">\n<head><title>{}</title></head>\n<body>\n<nav epub:type=\"toc\" id=\"toc\" role=\"doc-toc\"><h2>Contenido</h2><ol>{}</ol></nav>\n</body>\n</html>\n",
        escape_html(book_title),
        items
    )
}

fn opf_document(meta: &ProjectFile, lang: &str) -> String {
    let modified = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let identifier = format!("urn:uuid:{}", meta.project.id);
    let mut manifest = String::new();
    manifest.push_str("    <item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
    manifest.push_str("    <item id=\"title\" href=\"title.xhtml\" media-type=\"application/xhtml+xml\"/>\n");
    manifest.push_str("    <item id=\"content\" href=\"content.xhtml\" media-type=\"application/xhtml+xml\"/>\n");
    manifest.push_str("    <item id=\"css\" href=\"style.css\" media-type=\"text/css\"/>\n");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"pub-id\" xml:lang=\"{lang}\">\n  <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n    <dc:identifier id=\"pub-id\">{identifier}</dc:identifier>\n    <dc:title>{title}</dc:title>\n    <dc:creator>{author}</dc:creator>\n    <dc:language>{lang}</dc:language>\n    <meta property=\"dcterms:modified\">{modified}</meta>\n  </metadata>\n  <manifest>\n{manifest}  </manifest>\n  <spine>\n    <itemref idref=\"title\"/>\n    <itemref idref=\"content\"/>\n  </spine>\n</package>\n",
        identifier = escape_html(&identifier),
        title = escape_html(meta.book.title.trim()),
        author = escape_html(meta.book.author.trim()),
        manifest = manifest,
    )
}

/// Exporta el libro a un EPUB 3 y devuelve los bytes del archivo.
pub fn export_epub(
    meta: &ProjectFile,
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
    references: &[Reference],
) -> Result<Vec<u8>> {
    ensure_exportable(outline)?;
    let body = build_html_body(meta, outline, documents, references)?;
    let lang = if meta.book.language.trim().is_empty() {
        "es"
    } else {
        meta.book.language.trim()
    };
    let title = meta.book.title.trim().to_string();

    // Entradas de navegación: nodos con documento, en orden de lectura.
    let mut nav_entries: Vec<(String, String)> = Vec::new();
    fn collect_nav(nodes: &[OutlineNode], out: &mut Vec<(String, String)>) {
        for node in nodes {
            if !node.include_in_export {
                continue;
            }
            if node.kind.has_document() {
                out.push((format!("sec-{}", node.id), node.ui_title()));
            }
            collect_nav(&node.children, out);
        }
    }
    collect_nav(&outline.nodes, &mut nav_entries);

    let mut zip = ZipBuilder::new();
    // El EPUB exige `mimetype` como primera entrada y sin comprimir.
    zip.add("mimetype", b"application/epub+zip".to_vec());
    zip.add("META-INF/container.xml", container_xml().into_bytes());
    zip.add("style.css", HTML_STYLE.as_bytes().to_vec());
    zip.add("title.xhtml", xhtml_document(lang, &title, &title_page(meta)).into_bytes());
    zip.add("content.xhtml", xhtml_document(lang, &title, &body).into_bytes());
    zip.add("nav.xhtml", nav_document(lang, &title, &nav_entries).into_bytes());
    zip.add("content.opf", opf_document(meta, lang).into_bytes());

    Ok(zip.finish())
}

// Reexportes para el exportador DOCX.

/// Claves citadas del libro, en orden de aparición.
pub fn collect_cited_keys_public(
    outline: &Outline,
    documents: &HashMap<String, ProseDoc>,
) -> Vec<String> {
    collect_cited_keys(outline, documents)
}

/// Texto plano breve de una fuente para la bibliografía.
pub fn reference_plain_public(reference: &Reference) -> String {
    reference_plain(reference)
}

/// Texto plano de una lista de nodos ProseMirror.
pub fn collect_plain_text_public(nodes: &[ProseNode]) -> String {
    collect_plain_text(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::references::{ReferenceAuthor, ReferenceKind};

    fn sample_reference() -> Reference {
        Reference {
            id: "ref1".to_string(),
            kind: ReferenceKind::Book,
            cite_key: "test2024".to_string(),
            title: "Una obra de prueba".to_string(),
            authors: vec![ReferenceAuthor {
                given: "Ana".to_string(),
                family: "Test".to_string(),
            }],
            year: "2024".to_string(),
            publisher: "Editorial".to_string(),
            ..Default::default()
        }
    }

    fn sample_outline_and_docs() -> (Outline, HashMap<String, ProseDoc>) {
        let mut chapter = OutlineNode::new(NodeKind::Chapter, "Capítulo uno");
        chapter.id = "cap1".to_string();
        let outline = Outline {
            version: 1,
            nodes: vec![chapter],
        };

        let text = |value: &str| ProseNode {
            node_type: "text".to_string(),
            text: Some(value.to_string()),
            ..Default::default()
        };
        let bold = ProseNode {
            node_type: "text".to_string(),
            text: Some("mundo".to_string()),
            marks: vec![ProseMark {
                mark_type: "bold".to_string(),
                attrs: Default::default(),
            }],
            ..Default::default()
        };
        let paragraph = ProseNode {
            node_type: "paragraph".to_string(),
            content: vec![text("Hola "), bold, text("!")],
            ..Default::default()
        };
        let heading = ProseNode {
            node_type: "heading".to_string(),
            attrs: {
                let mut map = serde_json::Map::new();
                map.insert("level".to_string(), serde_json::Value::from(1));
                map
            },
            content: vec![text("Sección")],
            ..Default::default()
        };
        let list_item = ProseNode {
            node_type: "listItem".to_string(),
            content: vec![ProseNode {
                node_type: "paragraph".to_string(),
                content: vec![text("Elemento")],
                ..Default::default()
            }],
            ..Default::default()
        };
        let list = ProseNode {
            node_type: "bulletList".to_string(),
            content: vec![list_item],
            ..Default::default()
        };
        let citation = ProseNode {
            node_type: "citation".to_string(),
            attrs: {
                let mut map = serde_json::Map::new();
                map.insert("key".to_string(), serde_json::Value::String("test2024".to_string()));
                map
            },
            ..Default::default()
        };
        let footnote = ProseNode {
            node_type: "noteReference".to_string(),
            attrs: {
                let mut map = serde_json::Map::new();
                map.insert("kind".to_string(), serde_json::Value::String("footnote".to_string()));
                map.insert("body".to_string(), serde_json::Value::String("una nota".to_string()));
                map
            },
            ..Default::default()
        };
        let cited_paragraph = ProseNode {
            node_type: "paragraph".to_string(),
            content: vec![citation, text(" y "), footnote],
            ..Default::default()
        };
        let doc = ProseDoc {
            node_type: "doc".to_string(),
            content: vec![paragraph, heading, list, cited_paragraph],
        };
        let mut docs = HashMap::new();
        docs.insert("cap1".to_string(), doc);
        (outline, docs)
    }

    #[test]
    fn exporta_markdown_con_estructura_citas_y_notas() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Libro MD",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();
        let (outline, docs) = sample_outline_and_docs();
        let references = vec![sample_reference()];

        let markdown = export_markdown(&project.meta, &outline, &docs, &references).unwrap();
        assert!(markdown.contains("# Libro MD"));
        assert!(markdown.contains("**mundo**"));
        assert!(markdown.contains("### Sección"));
        assert!(markdown.contains("- Elemento"));
        assert!(markdown.contains("(Test, 2024)"));
        assert!(markdown.contains("[^fn1]"));
        assert!(markdown.contains("[^fn1]: una nota"));
        assert!(markdown.contains("## Referencias"));
        assert!(markdown.contains("Test, Ana (2024). Una obra de prueba. Editorial."));
    }

    #[test]
    fn exporta_html_valido_con_citas_y_notas() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Libro HTML",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();
        let (outline, docs) = sample_outline_and_docs();
        let references = vec![sample_reference()];

        let html = export_html(&project.meta, &outline, &docs, &references).unwrap();
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<strong>mundo</strong>"));
        assert!(html.contains("<h1>Sección</h1>"));
        assert!(html.contains("<li>Elemento</li>"));
        assert!(html.contains("(Test, 2024)"));
        assert!(html.contains("una nota"));
        assert!(html.contains("Referencias"));
        assert!(html.contains("</html>"));
    }

    #[test]
    fn exporta_epub_valido_con_estructura_esperada() {
        let parent = tempfile::tempdir().unwrap();
        let project = crate::project::Project::create(
            parent.path(),
            "Libro EPUB",
            "Autora",
            "",
            "",
            "es",
            "blanco",
        )
        .unwrap();
        let (outline, docs) = sample_outline_and_docs();
        let references = vec![sample_reference()];

        let epub = export_epub(&project.meta, &outline, &docs, &references).unwrap();
        // Firma de cabecera local de ZIP.
        assert_eq!(&epub[0..4], &[0x50, 0x4b, 0x03, 0x04]);
        // El mimetype va almacenado y contiene su tipo.
        assert!(epub
            .windows(b"application/epub+zip".len())
            .any(|w| w == b"application/epub+zip"));

        let entries = crate::zip::list_entries(&epub);
        assert_eq!(entries.first().map(String::as_str), Some("mimetype"));
        for expected in [
            "META-INF/container.xml",
            "content.opf",
            "nav.xhtml",
            "content.xhtml",
            "title.xhtml",
            "style.css",
        ] {
            assert!(
                entries.iter().any(|entry| entry == expected),
                "falta {expected} en {entries:?}"
            );
        }
    }
}

/// Comprueba que haya contenido exportable; evita archivos vacíos sin aviso.
pub fn ensure_exportable(outline: &Outline) -> Result<()> {
    fn has_content(nodes: &[OutlineNode]) -> bool {
        nodes.iter().any(|node| {
            node.include_in_export
                && (node.kind.has_document() || has_content(&node.children))
        })
    }
    if has_content(&outline.nodes) {
        Ok(())
    } else {
        Err(CoreError::EmptyBook)
    }
}
