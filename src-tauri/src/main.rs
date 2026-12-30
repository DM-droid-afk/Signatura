//! Aplicación de escritorio Signatura (Tauri v2).
//!
//! La interfaz sólo habla con el núcleo a través de los comandos de
//! `commands.rs`; toda la lógica de libros, disco y Typst vive en
//! `signatura-core`, que se prueba de forma independiente.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::AppState;

fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::list_templates,
            commands::default_projects_dir,
            commands::create_project,
            commands::open_project,
            commands::close_project,
            commands::project_summaries,
            commands::save_meta,
            commands::save_document,
            commands::add_node,
            commands::rename_node,
            commands::set_notes,
            commands::set_include,
            commands::delete_node,
            commands::move_node,
            commands::compile_preview,
            commands::export_pdf,
            commands::create_backup,
            commands::available_fonts,
            commands::import_image_path,
            commands::import_image_base64,
            commands::read_asset,
            commands::create_research_card,
            commands::save_research_card,
            commands::delete_research_card,
            commands::save_reference,
            commands::delete_reference,
            commands::import_bibtex,
            commands::export_bibtex,
            commands::import_bibtex_path,
            commands::save_bibtex,
            commands::export_cover_pdf,
            commands::export_cover_png,
            commands::export_markdown,
            commands::export_html,
            commands::export_epub,
            commands::export_docx,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Signatura no pudo iniciar: {error}");
        std::process::exit(1);
    }
}
