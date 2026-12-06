//! Verify `latest.json` signatures against the built installers.
//!
//! Run after a signed build:
//! `cargo run --example verify_updater -- ../artifacts`

use std::fs;
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use minisign_verify::{PublicKey, Signature};
use serde_json::Value;

fn find_artifact(root: &Path, filename: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(root).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_artifact(&path, filename) {
                return Some(found);
            }
        } else if path.file_name().and_then(|name| name.to_str()) == Some(filename) {
            return Some(path);
        }
    }
    None
}

fn verify_manifest(
    root: &Path,
    manifest_name: &str,
    edition: &str,
    public_key: &PublicKey,
) -> Result<(), String> {
    let manifest_path = root.join(manifest_name);
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(&manifest_path)
            .map_err(|error| format!("{manifest_path:?}: {error}"))?,
    )
    .map_err(|error| format!("{manifest_path:?}: {error}"))?;
    let platforms = manifest
        .get("platforms")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{manifest_name}: missing platforms"))?;

    for (target, entry) in platforms {
        let url = entry
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{manifest_name}/{target}: missing url"))?;
        let filename = url.rsplit('/').next().unwrap_or_default();
        let artifact = find_artifact(&root.join(edition), filename)
            .ok_or_else(|| format!("{manifest_name}/{target}: artifact not found: {filename}"))?;
        let signature_b64 = entry
            .get("signature")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{manifest_name}/{target}: missing signature"))?;
        let signature_text = STANDARD
            .decode(signature_b64)
            .map_err(|error| format!("{manifest_name}/{target}: signature base64: {error}"))?;
        let signature_text = String::from_utf8(signature_text)
            .map_err(|error| format!("{manifest_name}/{target}: signature utf8: {error}"))?;
        let signature = Signature::decode(&signature_text)
            .map_err(|error| format!("{manifest_name}/{target}: signature: {error}"))?;
        let bytes = fs::read(&artifact)
            .map_err(|error| format!("{manifest_name}/{target}: read {artifact:?}: {error}"))?;
        public_key
            .verify(&bytes, &signature, true)
            .map_err(|error| format!("{manifest_name}/{target}: signature mismatch: {error}"))?;
        println!("ok {manifest_name}/{target}: {filename}");
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../artifacts"));
    let config_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let config: Value = serde_json::from_str(
        &fs::read_to_string(&config_path).map_err(|error| format!("{config_path:?}: {error}"))?,
    )
    .map_err(|error| format!("{config_path:?}: {error}"))?;
    let pubkey = config
        .get("plugins")
        .and_then(|plugins| plugins.get("updater"))
        .and_then(|updater| updater.get("pubkey"))
        .and_then(Value::as_str)
        .ok_or("tauri.conf.json is missing plugins.updater.pubkey")?;
    let pubkey_text = STANDARD
        .decode(pubkey)
        .map_err(|error| format!("pubkey base64: {error}"))?;
    let pubkey_text =
        String::from_utf8(pubkey_text).map_err(|error| format!("pubkey utf8: {error}"))?;
    let public_key = PublicKey::decode(&pubkey_text).map_err(|error| format!("pubkey: {error}"))?;

    verify_manifest(&root, "latest.json", "full", &public_key)?;
    verify_manifest(&root, "latest-lite.json", "lite", &public_key)?;
    println!("updater signatures verified");
    Ok(())
}
