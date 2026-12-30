use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::{
    repositories::{
        external_http::{ExternalHttpRequest, ExternalHttpResponse},
        saved_connection::{self, SavedConnection},
        vault_export,
    },
    usecases::send_external_request,
};

// Keyring calls can wait for an unlock prompt, so every command runs off the main thread.
#[tauri::command]
pub async fn saved_connection_names() -> Result<Vec<String>, String> {
    let entry = saved_connection::keyring_entry()?;

    let connections = saved_connection::list(&entry)?;

    let mut names = Vec::new();
    for connection in connections {
        names.push(connection.name);
    }

    Ok(names)
}

#[tauri::command]
pub async fn saved_connection(name: String) -> Result<SavedConnection, String> {
    let entry = saved_connection::keyring_entry()?;

    let Some(connection) = saved_connection::read(&entry, &name)? else {
        return Err("Saved connection not found.".to_owned());
    };

    Ok(connection)
}

#[tauri::command]
pub async fn save_connection(connection: SavedConnection) -> Result<(), String> {
    let entry = saved_connection::keyring_entry()?;

    saved_connection::save(&entry, connection)?;

    Ok(())
}

#[tauri::command]
pub async fn forget_saved_connection(name: String) -> Result<(), String> {
    let entry = saved_connection::keyring_entry()?;

    saved_connection::forget(&entry, &name)?;

    Ok(())
}

// WebKitGTK and WKWebView ignore blob downloads, so the export goes through a native save dialog.
#[tauri::command]
pub async fn export_vault(
    app: AppHandle,
    file_name: String,
    content: String,
) -> Result<bool, String> {
    let Some(file_path) = app
        .dialog()
        .file()
        .set_file_name(file_name)
        .blocking_save_file()
    else {
        return Ok(false);
    };

    let path = file_path
        .into_path()
        .map_err(|error| format!("Could not resolve the export path: {error}"))?;

    vault_export::write(&path, content.as_bytes())
        .map_err(|error| format!("Could not export the vault: {error}"))?;

    Ok(true)
}

#[tauri::command]
pub async fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only https links can be opened.".to_owned());
    }

    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| format!("Could not open the link: {error}"))?;

    Ok(())
}

#[tauri::command]
pub async fn send_external_request(
    request: ExternalHttpRequest,
) -> Result<ExternalHttpResponse, String> {
    let response =
        send_external_request::send_external_request_usecase(send_external_request::RawParams {
            request,
        })
        .await?;

    Ok(response)
}
