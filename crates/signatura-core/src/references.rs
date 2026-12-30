//! Bibliografía y referencias del libro.
//!
//! Las fuentes viven en `refs/references.json` como JSON portable y se pueden
//! importar/exportar como BibTeX (`.bib`). Este módulo define el modelo de una
//! referencia, el parser de BibTeX y la serialización de vuelta a BibTeX.

use crate::model::new_id;
use serde::{Deserialize, Serialize};

/// Tipo de fuente bibliográfica.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceKind {
    Book,
    BookChapter,
    Article,
    Thesis,
    Report,
    Web,
    Manuscript,
    #[default]
    Other,
}

impl ReferenceKind {
    pub const ALL: [ReferenceKind; 8] = [
        ReferenceKind::Book,
        ReferenceKind::BookChapter,
        ReferenceKind::Article,
        ReferenceKind::Thesis,
        ReferenceKind::Report,
        ReferenceKind::Web,
        ReferenceKind::Manuscript,
        ReferenceKind::Other,
    ];

    /// Etiqueta para la interfaz.
    pub fn label(self) -> &'static str {
        match self {
            ReferenceKind::Book => "Libro",
            ReferenceKind::BookChapter => "Capítulo de libro",
            ReferenceKind::Article => "Artículo",
            ReferenceKind::Thesis => "Tesis",
            ReferenceKind::Report => "Informe",
            ReferenceKind::Web => "Web",
            ReferenceKind::Manuscript => "Manuscrito",
            ReferenceKind::Other => "Otro",
        }
    }

    /// Etiqueta de entrada BibTeX al exportar.
    fn bibtex_type(self) -> &'static str {
        match self {
            ReferenceKind::Book => "book",
            ReferenceKind::BookChapter => "inbook",
            ReferenceKind::Article => "article",
            ReferenceKind::Thesis => "phdthesis",
            ReferenceKind::Report => "techreport",
            ReferenceKind::Web => "misc",
            ReferenceKind::Manuscript => "unpublished",
            ReferenceKind::Other => "misc",
        }
    }
}

/// Autor o coordina de una referencia.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ReferenceAuthor {
    pub given: String,
    pub family: String,
}

/// Una fuente bibliográfica del libro.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Reference {
    pub id: String,
    pub kind: ReferenceKind,
    /// Clave de cita corta para insertar `@clave` en el texto.
    #[serde(default)]
    pub cite_key: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub authors: Vec<ReferenceAuthor>,
    /// Año como texto libre ("2024", "en prensa", "2024a").
    #[serde(default)]
    pub year: String,
    /// Revista (artículo) o título del contenedor (capítulo de libro).
    #[serde(default)]
    pub journal: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub volume: String,
    #[serde(default)]
    pub issue: String,
    #[serde(default)]
    pub pages: String,
    #[serde(default)]
    pub edition: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub accessed: String,
    /// Escuela (tesis) o institución (informes).
    #[serde(default)]
    pub institution: String,
    #[serde(default)]
    pub doi: String,
    #[serde(default)]
    pub note: String,
}

impl Reference {
    pub fn new(kind: ReferenceKind) -> Self {
        Self {
            id: new_id(),
            kind,
            ..Default::default()
        }
    }

    /// Título visible en la interfaz.
    pub fn ui_title(&self) -> String {
        let trimmed = self.title.trim();
        if !trimmed.is_empty() {
            trimmed.to_string()
        } else if self.cite_key.trim().is_empty() {
            self.kind.label().to_string()
        } else {
            self.cite_key.trim().to_string()
        }
    }

    /// "García" o "García y López" para mostrar junto a la cita.
    pub fn short_authors(&self) -> String {
        match self.authors.len() {
            0 => String::new(),
            1 => self.authors[0].family.clone(),
            2 => format!("{} y {}", self.authors[0].family, self.authors[1].family),
            _ => format!("{} et al.", self.authors[0].family),
        }
    }
}

/// Biblioteca completa persistida en `refs/references.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ReferenceLibrary {
    pub version: u32,
    #[serde(default)]
    pub references: Vec<Reference>,
}

impl ReferenceLibrary {
    pub fn new() -> Self {
        Self {
            version: 1,
            references: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Parser de BibTeX
// ---------------------------------------------------------------------------

/// Una entrada BibTeX cruda antes de mapearla a `Reference`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibtexEntry {
    pub entry_type: String,
    pub key: String,
    pub fields: Vec<(String, String)>,
}

struct BibParser {
    chars: Vec<char>,
    pos: usize,
}

impl BibParser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn eat_whitespace(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }

    /// Avanza hasta la siguiente '@' (ignorando texto y comentarios sueltos).
    fn find_at(&mut self) -> bool {
        while let Some(c) = self.peek() {
            if c == '@' {
                return true;
            }
            // Saltar comentarios de línea que empiezan por '%'.
            if c == '%' {
                while let Some(ch) = self.peek() {
                    self.pos += 1;
                    if ch == '\n' {
                        break;
                    }
                }
                continue;
            }
            self.pos += 1;
        }
        false
    }

    fn read_until(&mut self, stop: &[char]) -> String {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if stop.contains(&c) {
                break;
            }
            out.push(c);
            self.pos += 1;
        }
        out
    }

    /// Lee un valor entre llaves balancesadas. La '{' de apertura y la '}' que
    /// la cierra son delimitadores y no se incluyen; respetar `\{` y `\}`.
    fn read_braced(&mut self) -> String {
        self.pos += 1; // saltar la '{' de apertura
        let mut depth = 0usize;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c == '\\' {
                self.pos += 1;
                if let Some(escaped) = self.peek() {
                    out.push('\\');
                    out.push(escaped);
                    self.pos += 1;
                }
                continue;
            }
            if c == '{' {
                depth += 1;
                out.push(c);
                self.pos += 1;
                continue;
            }
            if c == '}' {
                if depth == 0 {
                    // Llave de cierre exterior: termina el valor.
                    self.pos += 1;
                    break;
                }
                depth -= 1;
                out.push(c);
                self.pos += 1;
                continue;
            }
            out.push(c);
            self.pos += 1;
        }
        out
    }

    /// Lee un valor entre comillas, respetando escapes.
    fn read_quoted(&mut self) -> String {
        self.pos += 1; // comilla de apertura
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c == '\\' {
                self.pos += 1;
                if let Some(escaped) = self.peek() {
                    out.push(escaped);
                    self.pos += 1;
                }
                continue;
            }
            if c == '"' {
                self.pos += 1;
                break;
            }
            out.push(c);
            self.pos += 1;
        }
        out
    }

    /// Lee un token simple hasta ',' o el cierre de la entrada.
    fn read_bare(&mut self, close: char) -> String {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c == ',' || c == close {
                break;
            }
            out.push(c);
            self.pos += 1;
        }
        out
    }

    fn next_entry(&mut self) -> Option<BibtexEntry> {
        if !self.find_at() {
            return None;
        }
        self.pos += 1; // '@'
        let entry_type = self.read_until(&['{', '(', ',']).trim().to_lowercase();
        let open = self.peek()?;
        if open != '{' && open != '(' {
            return None;
        }
        let close = if open == '{' { '}' } else { ')' };
        self.pos += 1;

        // La clave hasta la primera ',' o el cierre.
        let key = self.read_until(&[',', close]).trim().to_string();

        let mut fields: Vec<(String, String)> = Vec::new();
        loop {
            self.eat_whitespace();
            // Saltar comas sueltas entre campos.
            while self.peek() == Some(',') {
                self.pos += 1;
                self.eat_whitespace();
            }
            if self.peek() == Some(close) {
                self.pos += 1;
                break;
            }
            if self.peek().is_none() {
                break; // entrada sin cerrar: toleramos el final
            }
            let name = self.read_until(&['=']).trim().to_lowercase();
            if name.is_empty() {
                // No hay '=': algo raro; evitamos un bucle infinito.
                self.pos += 1;
                continue;
            }
            if self.peek() != Some('=') {
                continue;
            }
            self.pos += 1; // '='
            self.eat_whitespace();
            let value = match self.peek() {
                Some('{') => self.read_braced(),
                Some('"') => self.read_quoted(),
                _ => self.read_bare(close),
            };
            fields.push((name, value.trim().to_string()));
        }

        Some(BibtexEntry {
            entry_type,
            key,
            fields,
        })
    }
}

/// Convierte una entrada BibTeX en una `Reference`.
fn entry_to_reference(entry: &BibtexEntry) -> Reference {
    let kind = match entry.entry_type.as_str() {
        "book" => ReferenceKind::Book,
        "inbook" | "incollection" | "bookinbook" | "booklet" => ReferenceKind::BookChapter,
        "article" => ReferenceKind::Article,
        "phdthesis" | "mastersthesis" | "thesis" => ReferenceKind::Thesis,
        "techreport" | "report" => ReferenceKind::Report,
        "unpublished" | "manuscript" => ReferenceKind::Manuscript,
        "misc" | "online" | "electronic" | "www" => ReferenceKind::Web,
        _ => ReferenceKind::Other,
    };

    let get = |names: &[&str]| -> String {
        for name in names {
            if let Some((_, value)) = entry.fields.iter().find(|(k, _)| k == name) {
                let cleaned = clean_bibtex_value(value);
                if !cleaned.is_empty() {
                    return cleaned;
                }
            }
        }
        String::new()
    };

    let authors = parse_authors(&get(&["author"]));
    let title = get(&["title"]);
    let year = get(&["year", "date"]);
    let journal = get(&["journal", "journaltitle", "booktitle"]);
    let publisher = get(&["publisher"]);
    let volume = get(&["volume"]);
    let issue = get(&["number", "issue"]);
    let pages = get(&["pages"]);
    let edition = get(&["edition"]);
    let url = get(&["url"]);
    let accessed = get(&["urldate", "accessed", "access-date"]);
    let institution = get(&["school", "institution", "organization"]);
    let doi = get(&["doi"]);
    let note = get(&["note", "howpublished"]);

    let cite_key = {
        let provided = entry.key.trim();
        if !provided.is_empty() {
            sanitize_cite_key(provided)
        } else {
            generate_cite_key(&authors, &year, &title)
        }
    };

    Reference {
        id: new_id(),
        kind,
        cite_key,
        title,
        authors,
        year,
        journal,
        publisher,
        volume,
        issue,
        pages,
        edition,
        url,
        accessed,
        institution,
        doi,
        note,
    }
}

/// Limpia una etiqueta BibTeX: quita llaves envolventes y grupos de comandos
/// muy simples como `{\'a}` no se resuelven, pero sí se recortan los espacios.
fn clean_bibtex_value(value: &str) -> String {
    let mut out = value.trim().to_string();
    // Eliminar pares de llaves que envuelven todo el valor.
    while out.len() >= 2 && out.starts_with('{') && out.ends_with('}') {
        out = out[1..out.len() - 1].trim().to_string();
    }
    out
}

fn sanitize_cite_key(key: &str) -> String {
    key.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ':' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

fn generate_cite_key(authors: &[ReferenceAuthor], year: &str, title: &str) -> String {
    let year_digits: String = year.chars().filter(|c| c.is_ascii_digit()).collect();
    let base = authors
        .first()
        .map(|a| fold_key_part(&a.family))
        .or_else(|| title.split_whitespace().next().map(fold_key_part))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "ref".to_string());
    if year_digits.is_empty() {
        base
    } else {
        format!("{base}{year_digits}")
    }
}

/// Plega un carácter a su forma básica sin acento para las claves de cita.
fn fold_key_char(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    }
}

fn fold_key_part(part: &str) -> String {
    part.chars()
        .map(fold_key_char)
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// Separa la lista de autores por la palabra BibTeX «and».
fn parse_authors(raw: &str) -> Vec<ReferenceAuthor> {
    split_on_and(raw)
        .iter()
        .filter_map(|part| parse_single_author(part))
        .collect()
}

fn split_on_and(raw: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    for token in raw.split_whitespace() {
        if token.eq_ignore_ascii_case("and") && !current.trim().is_empty() {
            parts.push(current.trim().to_string());
            current.clear();
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(token);
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

fn parse_single_author(part: &str) -> Option<ReferenceAuthor> {
    let part = part.trim();
    if part.is_empty() {
        return None;
    }
    let part = part.trim_start_matches('{').trim_end_matches('}').trim();
    if let Some((family, given)) = part.split_once(',') {
        return Some(ReferenceAuthor {
            family: family.trim().to_string(),
            given: given.trim().to_string(),
        });
    }
    let mut tokens: Vec<String> = part.split_whitespace().map(|t| t.to_string()).collect();
    if tokens.is_empty() {
        return None;
    }
    if tokens.len() == 1 {
        let family = tokens.pop().unwrap_or_default();
        return Some(ReferenceAuthor {
            family,
            given: String::new(),
        });
    }
    // «Nombre (medio) Apellido»: el apellido es el último token.
    let family = tokens.pop().unwrap_or_default();
    let given = tokens.join(" ");
    Some(ReferenceAuthor { family, given })
}

/// Analiza un texto BibTeX completo y devuelve sus entradas utililes.
pub fn parse_bibtex(input: &str) -> Vec<Reference> {
    let mut parser = BibParser {
        chars: input.chars().collect(),
        pos: 0,
    };
    let mut references = Vec::new();
    while let Some(entry) = parser.next_entry() {
        // Las entradas de definición no son fuentes citables.
        if matches!(
            entry.entry_type.as_str(),
            "string" | "comment" | "preamble" | "set"
        ) {
            continue;
        }
        references.push(entry_to_reference(&entry));
    }
    references
}

// ---------------------------------------------------------------------------
// Serialización a BibTeX
// ---------------------------------------------------------------------------

fn escape_bibtex(value: &str) -> String {
    value.replace('\\', "\\textbackslash{}").replace('#', "\\#")
}

fn author_to_bibtex(author: &ReferenceAuthor) -> String {
    if author.given.trim().is_empty() {
        author.family.clone()
    } else {
        format!("{}, {}", author.family, author.given)
    }
}

/// Convierte una referencia a una entrada BibTeX.
pub fn reference_to_bibtex(reference: &Reference) -> String {
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut push = |name: &str, value: &str| {
        let value = value.trim();
        if !value.is_empty() {
            fields.push((name.to_string(), escape_bibtex(value)));
        }
    };

    if !reference.authors.is_empty() {
        let authors = reference
            .authors
            .iter()
            .map(author_to_bibtex)
            .collect::<Vec<_>>()
            .join(" and ");
        push("author", &authors);
    }
    push("title", &reference.title);
    match reference.kind {
        ReferenceKind::Article => push("journal", &reference.journal),
        ReferenceKind::BookChapter => push("booktitle", &reference.journal),
        _ => push("journal", &reference.journal),
    }
    push("year", &reference.year);
    push("volume", &reference.volume);
    push("number", &reference.issue);
    push("pages", &reference.pages);
    push("edition", &reference.edition);
    match reference.kind {
        ReferenceKind::Book | ReferenceKind::BookChapter => push("publisher", &reference.publisher),
        ReferenceKind::Thesis => push("school", &reference.institution),
        ReferenceKind::Report => push("institution", &reference.institution),
        _ => {}
    }
    push("doi", &reference.doi);
    push("url", &reference.url);
    push("note", &reference.note);

    let key = if reference.cite_key.trim().is_empty() {
        generate_cite_key(&reference.authors, &reference.year, &reference.title)
    } else {
        reference.cite_key.clone()
    };
    let mut out = format!("@{}{{{},\n", reference.kind.bibtex_type(), key);
    for (name, value) in fields {
        out.push_str(&format!("  {name} = {{{value}}},\n"));
    }
    out.push_str("}\n");
    out
}

/// Exporta toda la biblioteca como un único fichero BibTeX.
pub fn library_to_bibtex(library: &ReferenceLibrary) -> String {
    let mut out = String::new();
    for reference in &library.references {
        out.push_str(&reference_to_bibtex(reference));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIB: &str = r#"
@article{garcia2024,
  author  = {García, Ana and López, Luis},
  title   = {Un estudio del {PDF}},
  journal = {Revista de Pruebas},
  year    = {2024},
  volume  = {12},
  pages   = {34--56},
}

@book{srv2020,
  author    = {Silva, Ricardo},
  title     = {Maquetación editorial},
  publisher = {Editorial Ejemplo},
  year      = {2020},
  edition   = {2},
}

@phdthesis{novoa2019,
  author = {Novoa, Elena},
  title  = {Tipografía dinámica},
  school = {Universidad Central},
  year   = {2019},
}

@misc{web2023,
  title = {Una guía en línea},
  url   = {https://ejemplo.com},
  year  = {2023},
}
"#;

    #[test]
    fn parsea_entradas_bibtex_de_distintos_tipos() {
        let refs = parse_bibtex(BIB);
        assert_eq!(refs.len(), 4);

        let article = refs.iter().find(|r| r.cite_key == "garcia2024").unwrap();
        assert_eq!(article.kind, ReferenceKind::Article);
        assert_eq!(article.title, "Un estudio del {PDF}");
        assert_eq!(article.journal, "Revista de Pruebas");
        assert_eq!(article.volume, "12");
        assert_eq!(article.pages, "34--56");
        assert_eq!(article.authors.len(), 2);
        assert_eq!(article.authors[0].family, "García");
        assert_eq!(article.authors[0].given, "Ana");
        assert_eq!(article.authors[1].family, "López");

        let book = refs.iter().find(|r| r.cite_key == "srv2020").unwrap();
        assert_eq!(book.kind, ReferenceKind::Book);
        assert_eq!(book.publisher, "Editorial Ejemplo");
        assert_eq!(book.edition, "2");

        let thesis = refs.iter().find(|r| r.cite_key == "novoa2019").unwrap();
        assert_eq!(thesis.kind, ReferenceKind::Thesis);
        assert_eq!(thesis.institution, "Universidad Central");

        let web = refs.iter().find(|r| r.cite_key == "web2023").unwrap();
        assert_eq!(web.kind, ReferenceKind::Web);
        assert_eq!(web.url, "https://ejemplo.com");
    }

    #[test]
    fn genera_clave_de_cita_cuando_falta() {
        let entry = BibtexEntry {
            entry_type: "article".to_string(),
            key: String::new(),
            fields: vec![
                ("author".to_string(), "Pérez, Rosa".to_string()),
                ("year".to_string(), "2021".to_string()),
                ("title".to_string(), "_algo".to_string()),
            ],
        };
        let reference = entry_to_reference(&entry);
        assert_eq!(reference.cite_key, "perez2021");
    }

    #[test]
    fn ida_y_vuelta_a_bibtex_conserva_los_datos_clave() {
        let refs = parse_bibtex(BIB);
        let article = refs.iter().find(|r| r.cite_key == "garcia2024").unwrap();
        let bibtex = reference_to_bibtex(article);
        assert!(bibtex.starts_with("@article{garcia2024,"));
        assert!(bibtex.contains("author = {García, Ana and López, Luis}"));

        // Volver a parsear la entrada generada debe conservar los campos.
        let reparsed = parse_bibtex(&bibtex);
        assert_eq!(reparsed.len(), 1);
        let back = &reparsed[0];
        assert_eq!(back.cite_key, "garcia2024");
        assert_eq!(back.kind, ReferenceKind::Article);
        assert_eq!(back.title, article.title);
        assert_eq!(back.journal, article.journal);
        assert_eq!(back.authors.len(), 2);
    }

    #[test]
    fn exporta_biblioteca_completa() {
        let library = ReferenceLibrary {
            version: 1,
            references: parse_bibtex(BIB),
        };
        let bibtex = library_to_bibtex(&library);
        assert!(bibtex.contains("@article{garcia2024,"));
        assert!(bibtex.contains("@book{srv2020,"));
        assert!(bibtex.contains("@phdthesis{novoa2019,"));
        assert!(bibtex.contains("@misc{web2023,"));
    }

    #[test]
    fn autores_en_formacion_invertida_y_directa() {
        // Forma BibTeX «Apellido, Nombre» (sin ambigüedad, con apellido compuesto).
        let authors = parse_authors("García Curro, Ana and John Smith");
        assert_eq!(authors.len(), 2);
        assert_eq!(authors[0].family, "García Curro");
        assert_eq!(authors[0].given, "Ana");
        // Forma «Nombre Apellido» de dos token.
        assert_eq!(authors[1].family, "Smith");
        assert_eq!(authors[1].given, "John");
    }
}
