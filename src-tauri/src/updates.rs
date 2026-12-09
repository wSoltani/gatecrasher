//! Self-update from GitHub Releases. Nothing is downloaded until the person asks for it.

use std::sync::Mutex;

use gatecrasher_core::storage::Channel;
use gatecrasher_core::{ErrorKind, ErrorReport};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const STABLE: &str = "https://github.com/wSoltani/gatecrasher/releases/latest/download/latest.json";
const BETA: &str = "https://github.com/wSoltani/gatecrasher/releases/download/beta-channel/latest.json";

#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

fn failed(error: impl std::fmt::Display) -> ErrorReport {
    ErrorReport { kind: ErrorKind::Network, message: error.to_string(), subject: None }
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    pending: State<'_, Pending>,
    channel: Channel,
) -> Result<Option<UpdateInfo>, ErrorReport> {
    let endpoint = match channel {
        Channel::Stable => STABLE,
        Channel::Beta => BETA,
    };
    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint.parse().map_err(failed)?])
        .map_err(failed)?
        .build()
        .map_err(failed)?;
    let update = updater.check().await.map_err(failed)?;
    let info = update
        .as_ref()
        .map(|update| UpdateInfo { version: update.version.clone(), notes: update.body.clone() });
    *pending.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = update;
    Ok(info)
}

/// Downloads and installs the update found by `check_update`, then restarts the app.
#[tauri::command]
pub async fn install_update(app: AppHandle, pending: State<'_, Pending>) -> Result<(), ErrorReport> {
    let update = pending.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
    let update = update.ok_or_else(|| failed("no update is waiting"))?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(failed)?;
    app.restart()
}
