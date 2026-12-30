use tauri::Builder;

fn main() {
    Builder::default()
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
}