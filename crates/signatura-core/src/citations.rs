//! Motor de citación: estilos bibliográficos y formato de citas.
//!
//! Define el estilo de citación configurable del libro y formatea tanto las
//! citas en el texto como las entradas de la bibliografía final. Los estilos
//! incluidos son APA 7, MLA, Chicago (autor-fecha), IEEE y Vancouver.

use crate::references::Reference;
use serde::{Deserialize, Serialize};

/// Estilo de citación disponible para el libro.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CitationStyle {
    #[default]
    Apa7,
    Mla,
    Chicago,
    Ieee,
    Vancouver,
}

impl CitationStyle {
    pub const ALL: [CitationStyle; 5] = [
        CitationStyle::Apa7,
        CitationStyle::Mla,
        CitationStyle::Chicago,
        CitationStyle::Ieee,
        CitationStyle::Vancouver,
    ];

    /// Etiqueta para la interfaz.
    pub fn label(self) -> &'static str {
        match self {
            CitationStyle::Apa7 => "APA 7",
            CitationStyle::Mla => "MLA",
            CitationStyle::Chicago => "Chicago (autor-fecha)",
            CitationStyle::Ieee => "IEEE",
            CitationStyle::Vancouver => "Vancouver",
        }
    }

    /// Los estilos numéricos numeran las citas por orden de aparición.
    pub fn is_numeric(self) -> bool {
        matches!(self, CitationStyle::Ieee | CitationStyle::Vancouver)
    }

    /// Título de la sección final de referencias.
    pub fn bibliography_title(self) -> &'static str {
        match self {
            CitationStyle::Mla => "Obras citadas",
            CitationStyle::Chicago => "Bibliografía",
            _ => "Referencias",
        }
    }
}

/// Configuración de citación del libro (vive en `design.citations`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CitationsConfig {
    pub style: CitationStyle,
    /// Incluye la sección de referencias al final del libro.
    pub show_bibliography: bool,
}

impl Default for CitationsConfig {
    fn default() -> Self {
        Self {
            style: CitationStyle::default(),
            show_bibliography: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Utilidades de autores
// ---------------------------------------------------------------------------

/// Iniciales del nombre de pila: «Ana María» → «A. M.».
fn initials(reference_author: &crate::references::ReferenceAuthor) -> String {
    reference_author
        .given
        .split_whitespace()
        .filter_map(|token| token.chars().next())
        .map(|c| {
            c.to_uppercase()
                .next()
                .unwrap_or(c)
        })
        .map(|c| format!("{c}."))
        .collect::<Vec<_>>()
        .join(" ")
}

/// «García, A. M.» para APA.
fn apa_name(author: &crate::references::ReferenceAuthor) -> String {
    let ini = initials(author);
    if ini.is_empty() {
        author.family.clone()
    } else {
        format!("{}, {}", author.family, ini)
    }
}

/// Lista de autores en formato APA con «&» antes del último.
fn apa_authors(authors: &[crate::references::ReferenceAuthor]) -> String {
    let names: Vec<String> = authors.iter().map(apa_name).collect();
    join_with_and(&names)
}

/// Une una lista con comas y «y»/«&» antes del último elemento.
fn join_with_and(items: &[String]) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        2 => format!("{}, & {}", items[0], items[1]),
        _ => format!(
            "{}, & {}",
            items[..items.len() - 1].join(", "),
            items[items.len() - 1]
        ),
    }
}

/// «García et al.» para tres o más autores; si no, los apellidos unidos.
fn short_in_text_family(reference: &Reference) -> String {
    match reference.authors.len() {
        0 => "Autor".to_string(),
        1 => reference.authors[0].family.clone(),
        2 => format!(
            "{} & {}",
            reference.authors[0].family, reference.authors[1].family
        ),
        _ => format!("{} et al.", reference.authors[0].family),
    }
}

fn year_or_placeholder(reference: &Reference) -> String {
    let year = reference.year.trim();
    if year.is_empty() {
        "n.d.".to_string()
    } else {
        year.to_string()
    }
}

// ---------------------------------------------------------------------------
// Cita en el texto
// ---------------------------------------------------------------------------

/// Devuelve el texto de la cita tal como aparecerá en el flujo (el llamador se
/// encarga de escaparlo para Typst). `number` sólo se usa en estilos numéricos.
pub fn in_text_citation(
    style: CitationStyle,
    reference: &Reference,
    number: Option<usize>,
) -> String {
    match style {
        CitationStyle::Apa7 => format!("({}, {})", short_in_text_family(reference), year_or_placeholder(reference)),
        CitationStyle::Mla => format!(
            "({} {})",
            short_in_text_family(reference).replace(" & ", " y "),
            year_only(&reference.year)
        ),
        CitationStyle::Chicago => format!(
            "({} {})",
            short_in_text_family(reference).replace(" & ", " and "),
            year_only(&reference.year)
        ),
        CitationStyle::Ieee => format!("[{}]", number.unwrap_or(0)),
        CitationStyle::Vancouver => format!("({})", number.unwrap_or(0)),
    }
}

/// Extrae sólo los dígitos del año («2024a» → «2024»).
fn year_only(year: &str) -> String {
    let digits: String = year.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        "n.d.".to_string()
    } else {
        digits
    }
}

// ---------------------------------------------------------------------------
// Entrada de bibliografía (marcado Typst)
// ---------------------------------------------------------------------------

/// Escapa texto para el marcado de Typst dentro de la bibliografía.
fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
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
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Envuelve el título en cursiva de Typst.
fn emph(title: &str) -> String {
    if title.trim().is_empty() {
        String::new()
    } else {
        format!("#emph[{}]", esc(title.trim()))
    }
}

/// Construye la entrada de bibliografía en el estilo dado. `number` se usa en
/// los estilos numéricos (IEEE, Vancouver) para prefijar «[n]».
pub fn bibliography_entry(
    style: CitationStyle,
    reference: &Reference,
    number: Option<usize>,
) -> String {
    match style {
        CitationStyle::Apa7 => apa_entry(reference),
        CitationStyle::Mla => mla_entry(reference),
        CitationStyle::Chicago => chicago_entry(reference),
        CitationStyle::Ieee => ieee_entry(reference, number),
        CitationStyle::Vancouver => vancouver_entry(reference, number),
    }
}

fn apa_entry(reference: &Reference) -> String {
    let authors = apa_authors(&reference.authors);
    let year = if reference.year.trim().is_empty() {
        "(n.d.)".to_string()
    } else {
        format!("({})", reference.year.trim())
    };
    let title = emph(&reference.title);
    let mut out = String::new();
    if !authors.is_empty() {
        out.push_str(&authors);
        out.push(' ');
    }
    out.push_str(&year);
    out.push(' ');
    out.push_str(&title);
    out.push_str(". ");
    if reference.kind == crate::references::ReferenceKind::Book {
        if !reference.publisher.trim().is_empty() {
            out.push_str(&esc(reference.publisher.trim()));
            out.push('.');
        }
    } else {
        if !reference.journal.trim().is_empty() {
            out.push_str(&format!("#emph[{}]", esc(reference.journal.trim())));
            if !reference.volume.trim().is_empty() {
                out.push_str(&format!(", {}", esc(reference.volume.trim())));
            }
            if !reference.issue.trim().is_empty() {
                out.push_str(&format!("({})", esc(reference.issue.trim())));
            }
            out.push_str(", ");
        }
        if !reference.pages.trim().is_empty() {
            out.push_str(&format!("{}.", esc(reference.pages.trim())));
        }
    }
    append_doi_url(&mut out, reference);
    out
}

fn mla_entry(reference: &Reference) -> String {
    // Primer autor invertido, siguientes en orden natural.
    let mut names: Vec<String> = Vec::new();
    for (index, author) in reference.authors.iter().enumerate() {
        if index == 0 {
            names.push(format!("{}, {}", author.family, author.given));
        } else {
            let given = if author.given.trim().is_empty() {
                String::new()
            } else {
                format!("{} ", author.given.trim())
            };
            names.push(format!("{given}{}", author.family));
        }
    }
    let authors = names.join(", ");
    let mut out = String::new();
    if !authors.is_empty() {
        out.push_str(&esc(&authors));
        out.push_str(". ");
    }
    out.push_str(&emph(&reference.title));
    out.push_str(". ");
    let container = if !reference.journal.trim().is_empty() {
        reference.journal.trim()
    } else {
        reference.publisher.trim()
    };
    if !container.is_empty() {
        out.push_str(&emph(container));
        out.push_str(", ");
    }
    if !reference.year.trim().is_empty() {
        out.push_str(&esc(reference.year.trim()));
        out.push_str(", ");
    }
    if !reference.pages.trim().is_empty() {
        out.push_str(&format!("pp. {}.", esc(reference.pages.trim())));
    }
    append_doi_url(&mut out, reference);
    out
}

fn chicago_entry(reference: &Reference) -> String {
    let mut names: Vec<String> = Vec::new();
    for (index, author) in reference.authors.iter().enumerate() {
        if index == 0 {
            names.push(format!("{}, {}", author.family, author.given));
        } else {
            names.push(format!("{} {}", author.given, author.family));
        }
    }
    let authors = names.join(", and ");
    let mut out = String::new();
    if !authors.is_empty() {
        out.push_str(&esc(&authors));
        out.push_str(". ");
    }
    out.push_str(&emph(&reference.title));
    out.push_str(". ");
    if reference.kind == crate::references::ReferenceKind::Book
        || reference.kind == crate::references::ReferenceKind::BookChapter
    {
        if !reference.publisher.trim().is_empty() {
            out.push_str(&esc(reference.publisher.trim()));
            out.push_str(", ");
        }
    } else if !reference.journal.trim().is_empty() {
        out.push_str(&emph(&reference.journal.trim()));
        out.push(' ');
        if !reference.volume.trim().is_empty() {
            out.push_str(&esc(reference.volume.trim()));
            out.push_str(", ");
        }
    }
    if !reference.year.trim().is_empty() {
        out.push_str(&format!("({}). ", esc(reference.year.trim())));
    }
    if !reference.pages.trim().is_empty() {
        out.push_str(&esc(reference.pages.trim()));
    }
    append_doi_url(&mut out, reference);
    out
}

fn ieee_entry(reference: &Reference, number: Option<usize>) -> String {
    let mut names: Vec<String> = Vec::new();
    for author in &reference.authors {
        let ini = initials(author);
        if ini.is_empty() {
            names.push(author.family.clone());
        } else {
            names.push(format!("{ini} {}", author.family));
        }
    }
    let authors = names.join(", ");
    let mut out = String::new();
    if let Some(n) = number {
        // Los corchetes literales se escapan para el marcado de Typst.
        out.push_str(&format!("\\[{n}\\] "));
    }
    if !authors.is_empty() {
        out.push_str(&esc(&authors));
        out.push_str(", ");
    }
    out.push_str(&format!("“{},”", esc(reference.title.trim())));
    let container = if !reference.journal.trim().is_empty() {
        reference.journal.trim()
    } else {
        reference.publisher.trim()
    };
    if !container.is_empty() {
        out.push_str(&format!(" {},", emph(container)));
    }
    if !reference.year.trim().is_empty() {
        out.push_str(&format!(" {},", esc(reference.year.trim())));
    }
    out
}

fn vancouver_entry(reference: &Reference, number: Option<usize>) -> String {
    let mut names: Vec<String> = Vec::new();
    for author in &reference.authors {
        let ini: String = initials(author).chars().filter(|c| c.is_ascii_alphabetic()).collect();
        if ini.is_empty() {
            names.push(author.family.clone());
        } else {
            names.push(format!("{} {}", author.family, ini));
        }
    }
    let authors = names.join(", ");
    let mut out = String::new();
    if let Some(n) = number {
        out.push_str(&format!("{n}. "));
    }
    if !authors.is_empty() {
        out.push_str(&esc(&authors));
        out.push_str(". ");
    }
    out.push_str(&esc(reference.title.trim()));
    out.push_str(". ");
    let container = if !reference.journal.trim().is_empty() {
        reference.journal.trim()
    } else {
        reference.publisher.trim()
    };
    if !container.is_empty() {
        out.push_str(&esc(container));
        out.push_str(". ");
    }
    if !reference.year.trim().is_empty() {
        out.push_str(&esc(reference.year.trim()));
        out.push(';');
    }
    if !reference.volume.trim().is_empty() {
        out.push_str(&esc(reference.volume.trim()));
        if !reference.issue.trim().is_empty() {
            out.push_str(&format!("({})", esc(reference.issue.trim())));
        }
        out.push(':');
    }
    if !reference.pages.trim().is_empty() {
        out.push_str(&esc(reference.pages.trim()));
        out.push('.');
    }
    append_doi_url(&mut out, reference);
    out
}

fn append_doi_url(out: &mut String, reference: &Reference) {
    if !reference.doi.trim().is_empty() {
        out.push_str(&format!(" DOI {}", esc(reference.doi.trim())));
    } else if !reference.url.trim().is_empty() {
        out.push_str(&format!(" {}", esc(reference.url.trim())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::references::{ReferenceAuthor, ReferenceKind};

    fn sample() -> Reference {
        Reference {
            id: "ref1".to_string(),
            kind: ReferenceKind::Article,
            cite_key: "garcia2024".to_string(),
            title: "Un estudio del PDF".to_string(),
            authors: vec![
                ReferenceAuthor { given: "Ana".to_string(), family: "García".to_string() },
                ReferenceAuthor { given: "Luis".to_string(), family: "López".to_string() },
            ],
            year: "2024".to_string(),
            journal: "Revista de Pruebas".to_string(),
            publisher: String::new(),
            volume: "12".to_string(),
            issue: "3".to_string(),
            pages: "34--56".to_string(),
            edition: String::new(),
            url: String::new(),
            accessed: String::new(),
            institution: String::new(),
            doi: String::new(),
            note: String::new(),
        }
    }

    #[test]
    fn las_citas_en_el_texto_respetan_cada_estilo() {
        let reference = sample();
        assert_eq!(
            in_text_citation(CitationStyle::Apa7, &reference, None),
            "(García & López, 2024)"
        );
        assert_eq!(
            in_text_citation(CitationStyle::Mla, &reference, None),
            "(García y López 2024)"
        );
        assert_eq!(in_text_citation(CitationStyle::Ieee, &reference, Some(3)), "[3]");
        assert_eq!(
            in_text_citation(CitationStyle::Vancouver, &reference, Some(2)),
            "(2)"
        );
    }

    #[test]
    fn la_bibliografia_apa_incluye_autores_anio_y_revista() {
        let entry = bibliography_entry(CitationStyle::Apa7, &sample(), None);
        assert!(entry.contains("García, A., & López, L."));
        assert!(entry.contains("(2024)"));
        assert!(entry.contains("#emph[Un estudio del PDF]"));
        assert!(entry.contains("#emph[Revista de Pruebas]"));
        assert!(entry.contains("12(3)"));
    }

    #[test]
    fn ieee_numera_las_entradas() {
        let entry = bibliography_entry(CitationStyle::Ieee, &sample(), Some(7));
        assert!(entry.starts_with("\\[7\\] "));
        assert!(entry.contains("A. García"));
        assert!(entry.contains("“Un estudio del PDF,”"));
    }

    #[test]
    fn los_estilos_numericos_son_reconocidos() {
        assert!(CitationStyle::Ieee.is_numeric());
        assert!(CitationStyle::Vancouver.is_numeric());
        assert!(!CitationStyle::Apa7.is_numeric());
        assert!(!CitationStyle::Mla.is_numeric());
        assert!(!CitationStyle::Chicago.is_numeric());
    }

    #[test]
    fn las_iniciales_pilan_nombres_compuestos() {
        let author = ReferenceAuthor {
            given: "Ana María".to_string(),
            family: "García".to_string(),
        };
        assert_eq!(initials(&author), "A. M.");
        assert_eq!(apa_name(&author), "García, A. M.");
    }
}
