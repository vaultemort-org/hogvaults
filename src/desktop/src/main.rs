mod commands;
mod repositories;
mod usecases;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::saved_connection_names,
            commands::saved_connection,
            commands::save_connection,
            commands::forget_saved_connection,
            commands::export_vault,
            commands::open_link,
            commands::send_external_request,
        ])
        .run(tauri::generate_context!())
        .expect("run hogvaults desktop");
}
