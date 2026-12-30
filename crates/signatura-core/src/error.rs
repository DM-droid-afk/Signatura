use std::path::PathBuf;

/// Errores del núcleo con mensajes pensados para mostrarse tal cual al usuario.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("No se pudo leer ni escribir en {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("El proyecto no es válido: {0}")]
    InvalidProject(String),

    #[error("Ya existe una carpeta con ese nombre en {0}")]
    ProjectExists(PathBuf),

    #[error("No se encontró el elemento solicitado: {0}")]
    NotFound(String),

    #[error("La operación no es válida: {0}")]
    Validation(String),

    #[error("Error al interpretar {path}: {message}")]
    Parse { path: PathBuf, message: String },

    #[error("No se pudo serializar el proyecto: {0}")]
    Serialize(String),

    #[error("El libro no tiene contenido que componer. Añade o activa algún capítulo.")]
    EmptyBook,

    #[error("Typst no pudo componer el libro:\n{0}")]
    TypstCompile(String),

    #[error("No se pudo generar el PDF: {0}")]
    Pdf(String),

    #[error("No se pudo renderizar la vista previa: {0}")]
    Render(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;

/// Añade contexto de ruta a cualquier error de E/S.
pub(crate) trait IoContext<T> {
    fn with_path(self, path: impl Into<PathBuf>) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn with_path(self, path: impl Into<PathBuf>) -> Result<T> {
        self.map_err(|source| CoreError::Io {
            path: path.into(),
            source,
        })
    }
}
