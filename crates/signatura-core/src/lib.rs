//! Núcleo de Signatura.
//!
//! Este crate no depende de Tauri ni de la interfaz: contiene el modelo de un
//! libro, la persistencia local-first, las plantillas y el compilador Typst.
//! Puede probarse y reutilizarse desde cualquier binario o CLI.

pub mod citations;
pub mod docx;
pub mod error;
pub mod export;
pub mod model;
pub mod outline;
pub mod project;
pub mod references;
pub mod render;
pub mod research;
pub mod templates;
pub mod zip;

pub use error::{CoreError, Result};
