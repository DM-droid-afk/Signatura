//! Plantillas editoriales listas para usar.
//!
//! Cada plantilla define un diseño tipográfico completo y una estructura
//! inicial de libro. Los textos de ejemplo no se rellenan con «lorem ipsum»:
//! las escenas nacen vacías para que el autor empiece a escribir.

use crate::model::*;
use std::collections::HashMap;

pub const TEMPLATE_IDS: [&str; 5] = [
    "novela_clasica",
    "ensayo_moderno",
    "academico",
    "tecnico",
    "blanco",
];

/// Semilla generada por una plantilla.
pub struct TemplateSeed {
    pub outline: Outline,
    pub documents: HashMap<String, ProseDoc>,
}

pub fn template_infos() -> Vec<TemplateInfo> {
    TEMPLATE_IDS
        .iter()
        .filter_map(|id| template_info(id))
        .collect()
}

pub fn template_info(id: &str) -> Option<TemplateInfo> {
    let design = design_for(id)?;
    let (name, tagline, description, paper, ink, accent) = match id {
        "novela_clasica" => (
            "Novela clásica",
            "Serif editorial, sangrías y páginas espejo",
            "EB Garamond, caja de texto 5,5 × 8,5 pulg., sangría francesa de primera línea, capítulos centrados y folios en romanos para los preliminares.",
            "#f3ede1", "#2a2520", "#8b4a32",
        ),
        "ensayo_moderno" => (
            "Ensayo moderno",
            "Jerarquía limpia y aire entre párrafos",
            "Source Serif 4 para el cuerpo e Inter para los títulos. Sin sangría, con espacio entre párrafos y una caja A5 cómoda para leer.",
            "#f5f2ec", "#1f2321", "#3f6b5c",
        ),
        "academico" => (
            "Académico / Tesis",
            "A4, notas, citas y estructura de investigación",
            "Source Serif 4 e Inter en A4 con márgenes generosos, encabezados alternos, numeración romana en preliminares y secciones de investigación.",
            "#f4f1ea", "#1d222b", "#7a3b2e",
        ),
        "tecnico" => (
            "Libro técnico",
            "Sans serif, código monoespaciado y fichas claras",
            "Inter y JetBrains Mono en 7 × 10 pulg. Pensado para manuales: bloques de código, tablas, listas y capítulos que empiezan en página nueva.",
            "#eef0ee", "#1b2220", "#2f6b5f",
        ),
        "blanco" => (
            "En blanco",
            "Sólo lo esencial, todo configurable",
            "Una base neutra en A5 con tipografía clásica. Ajusta después página, fuentes y encabezados a tu gusto.",
            "#f4f1eb", "#24211d", "#6b6257",
        ),
        _ => return None,
    };

    Some(TemplateInfo {
        id: id.to_string(),
        name: name.to_string(),
        tagline: tagline.to_string(),
        description: description.to_string(),
        swatch_paper: paper.to_string(),
        swatch_ink: ink.to_string(),
        swatch_accent: accent.to_string(),
        serif: !matches!(id, "tecnico"),
        page_size_label: design.page.size.label().to_string(),
        body_font: design.typography.body_font.clone(),
    })
}

pub fn design_for(id: &str) -> Option<DesignConfig> {
    let base = DesignConfig::default();
    let design = match id {
        "novela_clasica" => DesignConfig {
            page: PageConfig {
                size: PageSize::Kdp5_5x8_5,
                margin_top_mm: 20.0,
                margin_bottom_mm: 22.0,
                margin_inside_mm: 19.0,
                margin_outside_mm: 14.0,
                gutter_mm: 3.0,
                mirror_margins: true,
                ..base.page.clone()
            },
            typography: TypographyConfig {
                body_font: "EB Garamond".into(),
                heading_font: "EB Garamond".into(),
                mono_font: "JetBrains Mono".into(),
                body_size_pt: 11.5,
                line_height: 1.48,
                paragraph_spacing_em: 0.0,
                first_line_indent_em: 1.5,
                justify: true,
                hyphenate: true,
                chapter_title_align: TextAlign::Center,
            },
            header_footer: HeaderFooterConfig {
                show_header: true,
                even_header: HeaderMode::BookTitle,
                odd_header: HeaderMode::ChapterTitle,
                show_page_number: true,
                roman_preliminaries: true,
                restart_page_at_body: true,
                hide_chapter_first_page: true,
            },
            cover: CoverConfig {
                background: CoverBackground::Ink,
                ..CoverConfig::default()
            },
            ..DesignConfig::default()
        },
        "ensayo_moderno" => DesignConfig {
            page: PageConfig {
                size: PageSize::A5,
                margin_top_mm: 22.0,
                margin_bottom_mm: 22.0,
                margin_inside_mm: 20.0,
                margin_outside_mm: 16.0,
                gutter_mm: 0.0,
                mirror_margins: true,
                ..base.page.clone()
            },
            typography: TypographyConfig {
                body_font: "Source Serif 4".into(),
                heading_font: "Inter".into(),
                mono_font: "JetBrains Mono".into(),
                body_size_pt: 11.0,
                line_height: 1.56,
                paragraph_spacing_em: 0.72,
                first_line_indent_em: 0.0,
                justify: true,
                hyphenate: true,
                chapter_title_align: TextAlign::Left,
            },
            header_footer: HeaderFooterConfig {
                show_header: true,
                even_header: HeaderMode::BookTitle,
                odd_header: HeaderMode::ChapterTitle,
                show_page_number: true,
                roman_preliminaries: true,
                restart_page_at_body: true,
                hide_chapter_first_page: true,
            },
            cover: CoverConfig {
                background: CoverBackground::Paper,
                ..CoverConfig::default()
            },
            ..DesignConfig::default()
        },
        "academico" => DesignConfig {
            page: PageConfig {
                size: PageSize::A4,
                margin_top_mm: 25.0,
                margin_bottom_mm: 25.0,
                margin_inside_mm: 25.0,
                margin_outside_mm: 22.0,
                gutter_mm: 0.0,
                mirror_margins: false,
                ..base.page.clone()
            },
            typography: TypographyConfig {
                body_font: "Source Serif 4".into(),
                heading_font: "Inter".into(),
                mono_font: "JetBrains Mono".into(),
                body_size_pt: 11.0,
                line_height: 1.5,
                paragraph_spacing_em: 0.55,
                first_line_indent_em: 0.0,
                justify: true,
                hyphenate: true,
                chapter_title_align: TextAlign::Left,
            },
            header_footer: HeaderFooterConfig {
                show_header: true,
                even_header: HeaderMode::BookTitle,
                odd_header: HeaderMode::ChapterTitle,
                show_page_number: true,
                roman_preliminaries: true,
                restart_page_at_body: true,
                hide_chapter_first_page: false,
            },
            cover: CoverConfig {
                background: CoverBackground::Slate,
                ..CoverConfig::default()
            },
            ..DesignConfig::default()
        },
        "tecnico" => DesignConfig {
            page: PageConfig {
                size: PageSize::Kdp7x10,
                margin_top_mm: 20.0,
                margin_bottom_mm: 22.0,
                margin_inside_mm: 20.0,
                margin_outside_mm: 16.0,
                gutter_mm: 0.0,
                mirror_margins: true,
                ..base.page.clone()
            },
            typography: TypographyConfig {
                body_font: "Inter".into(),
                heading_font: "Inter".into(),
                mono_font: "JetBrains Mono".into(),
                body_size_pt: 10.0,
                line_height: 1.46,
                paragraph_spacing_em: 0.6,
                first_line_indent_em: 0.0,
                justify: false,
                hyphenate: false,
                chapter_title_align: TextAlign::Left,
            },
            header_footer: HeaderFooterConfig {
                show_header: true,
                even_header: HeaderMode::BookTitle,
                odd_header: HeaderMode::ChapterTitle,
                show_page_number: true,
                roman_preliminaries: true,
                restart_page_at_body: true,
                hide_chapter_first_page: false,
            },
            cover: CoverConfig {
                background: CoverBackground::Forest,
                ..CoverConfig::default()
            },
            ..DesignConfig::default()
        },
        "blanco" => DesignConfig {
            page: PageConfig {
                size: PageSize::A5,
                margin_top_mm: 20.0,
                margin_bottom_mm: 20.0,
                margin_inside_mm: 20.0,
                margin_outside_mm: 20.0,
                gutter_mm: 0.0,
                mirror_margins: false,
                ..base.page.clone()
            },
            typography: TypographyConfig {
                body_font: "Libertinus Serif".into(),
                heading_font: "Libertinus Serif".into(),
                mono_font: "DejaVu Sans Mono".into(),
                body_size_pt: 11.0,
                line_height: 1.5,
                paragraph_spacing_em: 0.15,
                first_line_indent_em: 1.25,
                justify: true,
                hyphenate: true,
                chapter_title_align: TextAlign::Left,
            },
            header_footer: HeaderFooterConfig {
                show_header: false,
                even_header: HeaderMode::BookTitle,
                odd_header: HeaderMode::BookTitle,
                show_page_number: true,
                roman_preliminaries: false,
                restart_page_at_body: false,
                hide_chapter_first_page: false,
            },
            cover: CoverConfig {
                background: CoverBackground::Paper,
                ..CoverConfig::default()
            },
            ..DesignConfig::default()
        },
        _ => return None,
    };
    Some(design)
}

/// Construye el árbol y los documentos iniciales de una plantilla.
pub fn seed_for(id: &str, book: &BookMeta) -> Option<TemplateSeed> {
    if design_for(id).is_none() {
        return None;
    }
    let mut outline = Outline::default();
    let mut documents: HashMap<String, ProseDoc> = HashMap::new();
    let mut b = Builder {
        outline: &mut outline,
        documents: &mut documents,
    };

    // Preliminares comunes.
    b.node(None, NodeKind::Cover, "Portada", None);
    b.node(None, NodeKind::Copyright, "Créditos", Some(copyright_doc(book)));
    match id {
        "novela_clasica" => {
            b.node(None, NodeKind::Dedication, "Dedicatoria", Some(ProseDoc::empty()));
            b.node(None, NodeKind::Toc, "Índice", None);

            let part = b.node(None, NodeKind::Part, "Primera parte", None);
            for n in 1..=2 {
                let chapter = b.node(
                    part.as_deref(),
                    NodeKind::Chapter,
                    format!("Capítulo {n}"),
                    Some(ProseDoc::empty()),
                );
                b.node(chapter.as_deref(), NodeKind::Scene, "", Some(ProseDoc::empty()));
            }
        }
        "ensayo_moderno" => {
            b.node(None, NodeKind::Toc, "Índice", None);
            for title in ["Introducción", "Capítulo 1", "Capítulo 2", "Conclusión"] {
                b.node(None, NodeKind::Chapter, title, Some(ProseDoc::empty()));
            }
        }
        "academico" => {
            b.node(None, NodeKind::Toc, "Índice", None);
            for title in [
                "Resumen",
                "Capítulo 1. Introducción",
                "Capítulo 2. Marco teórico",
                "Capítulo 3. Metodología",
                "Capítulo 4. Resultados y discusión",
                "Conclusiones",
            ] {
                b.node(None, NodeKind::Chapter, title, Some(ProseDoc::empty()));
            }
            b.node(None, NodeKind::Appendix, "Apéndice A", Some(ProseDoc::empty()));
        }
        "tecnico" => {
            b.node(None, NodeKind::Toc, "Índice", None);
            for title in [
                "Introducción",
                "Capítulo 1. Fundamentos",
                "Capítulo 2. Implementación",
                "Capítulo 3. Buenas prácticas",
            ] {
                b.node(None, NodeKind::Chapter, title, Some(ProseDoc::empty()));
            }
            b.node(None, NodeKind::Appendix, "Apéndice A. Glosario", Some(ProseDoc::empty()));
        }
        _ => {
            b.node(None, NodeKind::Chapter, "Capítulo 1", Some(ProseDoc::empty()));
        }
    }

    Some(TemplateSeed {
        outline,
        documents,
    })
}

fn copyright_doc(book: &BookMeta) -> ProseDoc {
    let author = if book.author.trim().is_empty() {
        "el autor"
    } else {
        book.author.trim()
    };
    let mut content = vec![
        ProseNode::paragraph(format!("© {} {}", book.year, author)),
        ProseNode::paragraph(book.title.clone()),
    ];
    if !book.publisher.trim().is_empty() {
        content.push(ProseNode::paragraph(book.publisher.trim().to_string()));
    }
    content.push(ProseNode::paragraph(
        "Todos los derechos reservados. Queda prohibida la reproducción total o parcial de esta obra sin la autorización previa y por escrito de su autor, salvo citas breves con fines de reseña o estudio.",
    ));
    ProseDoc {
        node_type: "doc".to_string(),
        content,
    }
}

struct Builder<'a> {
    outline: &'a mut Outline,
    documents: &'a mut HashMap<String, ProseDoc>,
}

impl Builder<'_> {
    fn node(
        &mut self,
        parent: Option<&str>,
        kind: NodeKind,
        title: impl Into<String>,
        doc: Option<ProseDoc>,
    ) -> Option<String> {
        let id = self.outline.create_node(parent, kind, title, None).ok()?;
        if let Some(doc) = doc {
            self.documents.insert(id.clone(), doc);
        }
        Some(id)
    }
}
