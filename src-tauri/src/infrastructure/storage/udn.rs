use std::fs;
use std::path::PathBuf;

use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::config;

pub fn load_or_create(app: &AppHandle) -> Result<String, Box<dyn std::error::Error>> {
    let directory: PathBuf = app.path().app_config_dir()?;
    fs::create_dir_all(&directory)?;

    let path = directory.join("udn.txt");
    if let Ok(value) = fs::read_to_string(&path) {
        let value = value.trim();
        if !value.is_empty() {
            tracing::debug!("loaded device UDN: {value}");
            return Ok(value.to_string());
        }
    }

    let udn = format!("{}{}", config::UDN_PREFIX, Uuid::new_v4());
    fs::write(&path, &udn)?;
    tracing::info!("generated device UDN: {udn}");
    Ok(udn)
}
