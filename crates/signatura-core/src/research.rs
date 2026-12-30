//! Fichas de investigación: personajes, lugares, líneas de tiempo y notas.
//!
//! Cada ficha vive en `research/{id}.json` como JSON portable, igual que los
//! capítulos. Las fichas no se exportan al libro; son material de trabajo del
//! autor que acompaña la escritura.

use crate::model::{new_id, now_iso};
use serde::{Deserialize, Serialize};

/// Tipo de ficha de investigación.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ResearchKind {
    Character,
    Location,
    Timeline,
    Note,
}

impl ResearchKind {
    pub const ALL: [ResearchKind; 4] = [
        ResearchKind::Character,
        ResearchKind::Location,
        ResearchKind::Timeline,
        ResearchKind::Note,
    ];

    /// Etiqueta para la interfaz.
    pub fn label(self) -> &'static str {
        match self {
            ResearchKind::Character => "Personaje",
            ResearchKind::Location => "Lugar",
            ResearchKind::Timeline => "Línea de tiempo",
            ResearchKind::Note => "Nota",
        }
    }

    /// Título por defecto al crear una ficha vacía.
    pub fn default_title(self) -> &'static str {
        match self {
            ResearchKind::Note => "",
            other => other.label(),
        }
    }
}

impl Default for ResearchKind {
    fn default() -> Self {
        ResearchKind::Note
    }
}

/// Un suceso dentro de una línea de tiempo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResearchEvent {
    pub id: String,
    /// Momento del suceso: fecha ISO o texto libre ("Tercera Edad, 2941").
    pub when: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
}

impl ResearchEvent {
    pub fn new() -> Self {
        Self {
            id: new_id(),
            when: String::new(),
            title: String::new(),
            description: String::new(),
        }
    }
}

/// Ficha de investigación persistida en `research/{id}.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResearchCard {
    pub id: String,
    pub kind: ResearchKind,
    pub title: String,
    /// Cuerpo en texto libre (se muestra tal cual en el inspector).
    pub body: String,
    /// Etiquetas libres para filtrar y buscar.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Ids de nodos del árbol a los que se vincula la ficha (opcional).
    #[serde(default)]
    pub links: Vec<String>,
    /// Sucesos ordenados; sólo se usan en fichas de tipo `timeline`.
    #[serde(default)]
    pub events: Vec<ResearchEvent>,
    pub created_at: String,
    pub updated_at: String,
}

impl ResearchCard {
    pub fn new(kind: ResearchKind, title: impl Into<String>) -> Self {
        let now = now_iso();
        let title = title.into().trim().to_string();
        let title = if title.is_empty() {
            kind.default_title().to_string()
        } else {
            title
        };
        Self {
            id: new_id(),
            kind,
            title,
            body: String::new(),
            tags: Vec::new(),
            links: Vec::new(),
            events: Vec::new(),
            created_at: now.clone(),
            updated_at: now,
        }
    }

    /// Título visible en la interfaz (las notas vacías muestran una pista).
    pub fn ui_title(&self) -> String {
        let trimmed = self.title.trim();
        if !trimmed.is_empty() {
            trimmed.to_string()
        } else {
            self.kind.label().to_string()
        }
    }
}

/// Wrapper versionado del archivo `research/{id}.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StoredCard {
    pub version: u32,
    pub card: ResearchCard,
}

impl StoredCard {
    pub fn new(card: ResearchCard) -> Self {
        Self { version: 1, card }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::is_safe_id;

    #[test]
    fn una_ficha_nace_con_identificador_y_titulo_seguros() {
        let card = ResearchCard::new(ResearchKind::Character, "  Aria  ");
        assert!(is_safe_id(&card.id));
        assert_eq!(card.title, "Aria");
        assert_eq!(card.kind, ResearchKind::Character);
        assert!(card.events.is_empty());

        // Una nota sin título conserva su etiqueta como título visible.
        let note = ResearchCard::new(ResearchKind::Note, "");
        assert_eq!(note.ui_title(), "Nota");
    }

    #[test]
    fn las_fichas_sobreviven_al_json_sin_perder_campos() {
        let mut card = ResearchCard::new(ResearchKind::Timeline, "Guerra");
        card.tags = vec!["guerra".to_string(), "trama".to_string()];
        card.links = vec!["abc123".to_string()];
        let mut event = ResearchEvent::new();
        event.when = "2941 T.E.".to_string();
        event.title = "Caída".to_string();
        card.events = vec![event];

        let json = serde_json::to_string(&StoredCard::new(card.clone())).unwrap();
        let back: StoredCard = serde_json::from_str(&json).unwrap();
        assert_eq!(back.card, card);
        assert_eq!(back.version, 1);
    }

    #[test]
    fn los_campos_opcionales_tienen_valores_por_defecto() {
        // Un archivo antiguo sin tags/links/events debe cargar sin error.
        let minimal = r#"{"version":1,"card":{"id":"abc","kind":"note","title":"x","body":"","created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z"}}"#;
        let stored: StoredCard = serde_json::from_str(minimal).unwrap();
        assert!(stored.card.tags.is_empty());
        assert!(stored.card.links.is_empty());
        assert!(stored.card.events.is_empty());
    }
}
