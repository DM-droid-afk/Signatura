use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;
use chrono::NaiveDateTime;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectMetadata {
    pub id: Uuid,
    pub title: String,
    pub subtitle: Option<String>,
    pub author: String,
    pub publisher: Option<String>,
    pub language: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub template: String,
    pub page: PageConfig,
    pub font: FontConfig,
    pub export: ExportOptions,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PageConfig {
    pub size: String,
    pub margins: Margins,
    pub mirror: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Margins {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    pub gutter: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FontConfig {
    pub family: String,
    pub size: f32,
    pub line_height: f32,
    pub hyphenation: bool,
    pub fallback: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ExportOptions {
    pub pdf: bool,
    pub epub: bool,
    pub docx: bool,
    pub markdown: bool,
    pub odt: bool,
    pub rtf: bool,
}