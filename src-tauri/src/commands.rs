//! Thin wrappers: each command runs one core operation off the main thread and reports
//! failures as an `ErrorReport` the interface can word.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatecrasher_core::app::{
    BackupEntry, ConfigFile, CoreModStatus, Folders, InstallPlan, InstallRequest, Library, Lookup, Outcome,
    PlayState, ProfileFile, StorageSummary, WriteTests,
};
use gatecrasher_core::checks::Fix;
use gatecrasher_core::detect::FoundInstall;
use gatecrasher_core::game::{Game, LaunchMethod, LaunchOptions, WriteMethod};
use gatecrasher_core::storage::{Activity, Profile, Settings, Waiting};
use gatecrasher_core::usage::Report;
use gatecrasher_core::workshop::{self, Item};
use gatecrasher_core::{App, Error, ErrorKind, ErrorReport};
use serde::Serialize;
use tauri::ipc::Invoke;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

use crate::updates;

type Core<'a> = State<'a, Arc<App>>;
type Reply<T> = Result<T, ErrorReport>;

fn internal(error: impl std::fmt::Display) -> ErrorReport {
    ErrorReport { kind: ErrorKind::Internal, message: error.to_string(), subject: None }
}

/// Runs blocking core work on the thread pool so the window stays responsive.
async fn run<T, F>(core: &Arc<App>, work: F) -> Reply<T>
where
    T: Send + 'static,
    F: FnOnce(&Arc<App>) -> gatecrasher_core::Result<T> + Send + 'static,
{
    let core = Arc::clone(core);
    let outcome = tauri::async_runtime::spawn_blocking(move || work(&core)).await.map_err(internal)?;
    outcome.map_err(|error| {
        log::warn!("{error}");
        ErrorReport::from(&error)
    })
}

/// Lets the window show preview images from a game's mod folders.
fn allow_images(handle: &AppHandle, game: &Game) {
    for root in &game.mod_roots {
        if let Err(error) = handle.asset_protocol_scope().allow_directory(&root.path, true) {
            log::warn!("could not allow images from {}: {error}", root.path.display());
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Boot {
    games: Vec<Game>,
    settings: Settings,
    version: String,
    log_file: PathBuf,
}

#[tauri::command]
async fn boot(handle: AppHandle, core: Core<'_>) -> Reply<Boot> {
    let version = handle.package_info().version.to_string();
    let log_file = log_file(&handle)?;
    let boot = run(&core, move |core| {
        Ok(Boot { games: core.games()?, settings: core.settings()?, version, log_file })
    })
    .await?;
    boot.games.iter().for_each(|game| allow_images(&handle, game));
    Ok(boot)
}

#[tauri::command]
async fn save_settings(core: Core<'_>, settings: Settings) -> Reply<()> {
    run(&core, move |core| core.save_settings(&settings)).await
}

/// What a usage report holds right now, for the person to read.
#[tauri::command]
async fn usage_report(core: Core<'_>) -> Reply<Report> {
    run(&core, |core| core.usage_report()).await
}

/// Sends the usage message that is due, if any. A failure waits for the next start.
#[tauri::command]
async fn report_usage(core: Core<'_>) -> Reply<()> {
    let core = Arc::clone(&core);
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = core.report_usage() {
            log::info!("usage data not sent: {error}");
        }
    })
    .await
    .map_err(internal)
}

// Games and folders

#[tauri::command]
async fn detect_installs(core: Core<'_>) -> Reply<Vec<FoundInstall>> {
    run(&core, |core| Ok(core.detect())).await
}

#[tauri::command]
async fn inspect_game_folder(core: Core<'_>, folder: PathBuf) -> Reply<FoundInstall> {
    run(&core, move |core| core.inspect_folder(&folder)).await
}

#[tauri::command]
async fn add_install(handle: AppHandle, core: Core<'_>, install: FoundInstall) -> Reply<Vec<Game>> {
    let games = run(&core, move |core| {
        core.add_install(&install)?;
        core.games()
    })
    .await?;
    games.iter().for_each(|game| allow_images(&handle, game));
    Ok(games)
}

#[tauri::command]
async fn remove_game(core: Core<'_>, game_id: i64) -> Reply<Vec<Game>> {
    run(&core, move |core| {
        core.remove_game(game_id)?;
        core.games()
    })
    .await
}

#[tauri::command]
async fn mod_counts(core: Core<'_>) -> Reply<HashMap<i64, usize>> {
    run(&core, |core| core.mod_counts()).await
}

#[tauri::command]
async fn game_folders(core: Core<'_>, game_id: i64) -> Reply<Folders> {
    run(&core, move |core| core.folders(game_id)).await
}

#[tauri::command]
async fn inspect_data_folder(core: Core<'_>, folder: PathBuf) -> Reply<PathBuf> {
    run(&core, move |core| core.inspect_data_folder(&folder)).await
}

#[tauri::command]
async fn set_data_dir(handle: AppHandle, core: Core<'_>, game_id: i64, folder: PathBuf) -> Reply<Game> {
    let game = run(&core, move |core| core.set_data_dir(game_id, &folder)).await?;
    allow_images(&handle, &game);
    Ok(game)
}

#[tauri::command]
async fn set_config_dir(core: Core<'_>, game_id: i64, folder: PathBuf) -> Reply<Game> {
    run(&core, move |core| core.set_config_dir(game_id, &folder)).await
}

#[tauri::command]
async fn add_mod_root(handle: AppHandle, core: Core<'_>, game_id: i64, folder: PathBuf) -> Reply<Game> {
    let game = run(&core, move |core| core.add_mod_root(game_id, &folder)).await?;
    allow_images(&handle, &game);
    Ok(game)
}

#[tauri::command]
async fn remove_mod_root(core: Core<'_>, game_id: i64, folder: PathBuf) -> Reply<Game> {
    run(&core, move |core| core.remove_mod_root(game_id, &folder)).await
}

#[tauri::command]
async fn create_mod_root(core: Core<'_>, game_id: i64, folder: PathBuf) -> Reply<()> {
    run(&core, move |core| core.create_mod_root(game_id, &folder)).await
}

#[tauri::command]
async fn set_write_method(core: Core<'_>, game_id: i64, method: WriteMethod) -> Reply<Game> {
    run(&core, move |core| core.set_write_method(game_id, method)).await
}

#[tauri::command]
async fn set_launch(
    core: Core<'_>,
    game_id: i64,
    method: LaunchMethod,
    options: LaunchOptions,
) -> Reply<Game> {
    run(&core, move |core| core.set_launch(game_id, method, options)).await
}

#[tauri::command]
async fn test_writing(core: Core<'_>, game_id: i64) -> Reply<WriteTests> {
    run(&core, move |core| core.test_writing(game_id)).await
}

#[tauri::command]
async fn finish_setup(core: Core<'_>) -> Reply<Settings> {
    run(&core, |core| {
        core.finish_setup()?;
        core.settings()
    })
    .await
}

// Mods

#[tauri::command]
async fn library(core: Core<'_>, game_id: i64, rescan: bool) -> Reply<Library> {
    run(&core, move |core| core.library(game_id, rescan)).await
}

#[tauri::command]
async fn set_enabled(core: Core<'_>, game_id: i64, keys: Vec<String>, enabled: bool) -> Reply<Outcome> {
    run(&core, move |core| core.set_enabled(game_id, &keys, enabled)).await
}

#[tauri::command]
async fn remove_mods(core: Core<'_>, game_id: i64, keys: Vec<String>) -> Reply<Outcome> {
    run(&core, move |core| core.remove_mods(game_id, &keys)).await
}

#[tauri::command]
async fn apply_fix(core: Core<'_>, game_id: i64, fix: Fix) -> Reply<Outcome> {
    run(&core, move |core| core.apply_fix(game_id, fix)).await
}

#[tauri::command]
async fn ignore_finding(core: Core<'_>, game_id: i64, finding: String, ignored: bool) -> Reply<Library> {
    run(&core, move |core| core.ignore_finding(game_id, &finding, ignored)).await
}

#[tauri::command]
async fn set_mod_tags(core: Core<'_>, game_id: i64, dlc_name: String, tags: Vec<String>) -> Reply<()> {
    run(&core, move |core| core.set_tags(game_id, &dlc_name, tags)).await
}

#[tauri::command]
async fn set_mod_description(
    core: Core<'_>,
    game_id: i64,
    dlc_name: String,
    description: Option<String>,
) -> Reply<()> {
    run(&core, move |core| core.set_description(game_id, &dlc_name, description)).await
}

#[tauri::command]
async fn set_mod_broken(core: Core<'_>, game_id: i64, dlc_name: String, broken: bool) -> Reply<()> {
    run(&core, move |core| core.set_broken(game_id, &dlc_name, broken)).await
}

#[tauri::command]
async fn undo(core: Core<'_>, activity_id: i64) -> Reply<Option<Library>> {
    run(&core, move |core| core.undo(activity_id)).await
}

#[tauri::command]
async fn activity(core: Core<'_>, before: Option<i64>, limit: u32) -> Reply<Vec<Activity>> {
    run(&core, move |core| core.activity(before, limit)).await
}

// Config files

#[tauri::command]
async fn read_config(core: Core<'_>, game_id: i64, key: String, file: String) -> Reply<ConfigFile> {
    run(&core, move |core| core.read_config(game_id, &key, &file)).await
}

#[tauri::command]
async fn write_config(
    core: Core<'_>,
    game_id: i64,
    key: String,
    file: String,
    text: String,
) -> Reply<ConfigFile> {
    run(&core, move |core| core.write_config(game_id, &key, &file, &text)).await
}

#[tauri::command]
async fn restore_config(core: Core<'_>, game_id: i64, key: String, file: String) -> Reply<ConfigFile> {
    run(&core, move |core| core.restore_config(game_id, &key, &file)).await
}

// Install

#[tauri::command]
async fn inspect_install(core: Core<'_>, game_id: i64, source: PathBuf) -> Reply<InstallPlan> {
    run(&core, move |core| core.inspect_install(game_id, &source)).await
}

#[tauri::command]
async fn cancel_install(core: Core<'_>, token: String) -> Reply<()> {
    run(&core, move |core| {
        core.cancel_install(&token);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn install(core: Core<'_>, game_id: i64, request: InstallRequest) -> Reply<Outcome> {
    run(&core, move |core| core.install(game_id, &request)).await
}

#[tauri::command]
async fn kept_archive(core: Core<'_>, game_id: i64, dlc_name: String) -> Reply<PathBuf> {
    run(&core, move |core| core.kept_archive(game_id, &dlc_name)).await
}

// Get mods

#[tauri::command]
async fn workshop_lookup(core: Core<'_>, input: String) -> Reply<Vec<Lookup>> {
    run(&core, move |core| core.workshop_lookup(&input)).await
}

#[tauri::command]
async fn workshop_item(core: Core<'_>, workshop_id: u64) -> Reply<Lookup> {
    run(&core, move |core| core.workshop_item(workshop_id)).await
}

#[tauri::command]
async fn waiting_list(core: Core<'_>) -> Reply<Vec<Waiting>> {
    run(&core, |core| core.waiting()).await
}

#[tauri::command]
async fn add_waiting(core: Core<'_>, item: Item, opened: bool) -> Reply<Vec<Waiting>> {
    run(&core, move |core| core.add_waiting(&item, opened)).await
}

#[tauri::command]
async fn forget_waiting(core: Core<'_>, workshop_id: u64) -> Reply<Vec<Waiting>> {
    run(&core, move |core| core.forget_waiting(workshop_id)).await
}

#[tauri::command]
async fn core_mods(core: Core<'_>, game_id: i64) -> Reply<Vec<CoreModStatus>> {
    run(&core, move |core| core.core_mods(game_id)).await
}

#[tauri::command]
async fn download_core_mod(core: Core<'_>, dlc_name: String) -> Reply<u64> {
    run(&core, move |core| core.download_core_mod(&dlc_name)).await
}

#[tauri::command]
async fn cancel_download(core: Core<'_>, id: u64) -> Reply<()> {
    run(&core, move |core| {
        core.cancel_download(id);
        Ok(())
    })
    .await
}

// Profiles

#[tauri::command]
async fn profiles(core: Core<'_>, game_id: i64) -> Reply<Vec<Profile>> {
    run(&core, move |core| core.profiles(game_id)).await
}

#[tauri::command]
async fn create_profile(core: Core<'_>, game_id: i64, name: String, copy_current: bool) -> Reply<Profile> {
    run(&core, move |core| core.create_profile(game_id, &name, copy_current)).await
}

#[tauri::command]
async fn rename_profile(core: Core<'_>, profile_id: i64, name: String) -> Reply<()> {
    run(&core, move |core| core.rename_profile(profile_id, &name)).await
}

#[tauri::command]
async fn duplicate_profile(core: Core<'_>, profile_id: i64) -> Reply<Profile> {
    run(&core, move |core| core.duplicate_profile(profile_id)).await
}

#[tauri::command]
async fn delete_profile(core: Core<'_>, profile_id: i64) -> Reply<i64> {
    run(&core, move |core| core.delete_profile(profile_id)).await
}

#[tauri::command]
async fn switch_profile(core: Core<'_>, profile_id: i64) -> Reply<Outcome> {
    run(&core, move |core| core.switch_profile(profile_id)).await
}

#[tauri::command]
async fn export_profile(core: Core<'_>, profile_id: i64, file: PathBuf) -> Reply<()> {
    run(&core, move |core| core.export_profile(profile_id, &file)).await
}

#[tauri::command]
async fn read_profile_file(core: Core<'_>, game_id: i64, file: PathBuf) -> Reply<ProfileFile> {
    run(&core, move |core| core.read_profile_file(game_id, &file)).await
}

#[tauri::command]
async fn import_profile(core: Core<'_>, game_id: i64, file: PathBuf, add_missing: bool) -> Reply<Profile> {
    run(&core, move |core| core.import_profile(game_id, &file, add_missing)).await
}

// Launch

#[tauri::command]
async fn play_state(core: Core<'_>, game_id: i64) -> Reply<PlayState> {
    run(&core, move |core| core.play_state(game_id)).await
}

#[tauri::command]
async fn launch(handle: AppHandle, core: Core<'_>, game_id: i64) -> Reply<()> {
    let link = run(&core, move |core| core.launch(game_id)).await?;
    match link {
        Some(link) => handle.opener().open_url(link, None::<&str>).map_err(internal),
        None => Ok(()),
    }
}

#[tauri::command]
async fn launch_line_to_paste(core: Core<'_>, game_id: i64) -> Reply<Option<String>> {
    run(&core, move |core| core.launch_line_to_paste(game_id)).await
}

#[tauri::command]
async fn dismiss_crash(core: Core<'_>, game_id: i64) -> Reply<()> {
    run(&core, move |core| core.dismiss_crash(game_id)).await
}

// General fixes

#[tauri::command]
async fn reset_settings(core: Core<'_>, game_id: i64) -> Reply<Outcome> {
    run(&core, move |core| core.reset_settings(game_id)).await
}

/// Opens the store's check of the game's files. `false` when the store has no link for it.
#[tauri::command]
async fn verify_files(handle: AppHandle, core: Core<'_>, game_id: i64) -> Reply<bool> {
    match run(&core, move |core| core.verify_link(game_id)).await? {
        Some(link) => handle.opener().open_url(link, None::<&str>).map(|()| true).map_err(internal),
        None => Ok(false),
    }
}

#[tauri::command]
async fn find_problem_mod(core: Core<'_>, game_id: i64) -> Reply<Library> {
    run(&core, move |core| core.find_problem_mod(game_id)).await
}

#[tauri::command]
async fn answer_search(core: Core<'_>, game_id: i64, round: u32, still_happens: bool) -> Reply<Library> {
    run(&core, move |core| core.answer_search(game_id, round, still_happens)).await
}

#[tauri::command]
async fn end_search(core: Core<'_>, game_id: i64, turn_off_found: bool) -> Reply<Outcome> {
    run(&core, move |core| core.end_search(game_id, turn_off_found)).await
}

// Storage and backups

#[tauri::command]
async fn storage_summary(core: Core<'_>) -> Reply<StorageSummary> {
    run(&core, |core| core.storage_summary()).await
}

#[tauri::command]
async fn clean_archives(core: Core<'_>) -> Reply<StorageSummary> {
    run(&core, |core| core.clean_archives()).await
}

#[tauri::command]
async fn restore_recycled(core: Core<'_>, id: i64) -> Reply<StorageSummary> {
    run(&core, move |core| core.restore_recycled(id)).await
}

#[tauri::command]
async fn empty_recycle(core: Core<'_>) -> Reply<StorageSummary> {
    run(&core, |core| core.empty_recycle()).await
}

#[tauri::command]
async fn backups(core: Core<'_>) -> Reply<Vec<BackupEntry>> {
    run(&core, |core| core.backups()).await
}

#[tauri::command]
async fn restore_backup(core: Core<'_>, backup_id: i64) -> Reply<()> {
    run(&core, move |core| core.restore_backup(backup_id)).await
}

// The world outside the window

#[tauri::command]
async fn diagnostics(handle: AppHandle, core: Core<'_>) -> Reply<String> {
    let version = handle.package_info().version.to_string();
    let log = log_file(&handle)?;
    run(&core, move |core| {
        let mut report = core.diagnostics(&version)?;
        let recent = std::fs::read_to_string(log).unwrap_or_default();
        let warnings: Vec<&str> =
            recent.lines().filter(|line| line.contains("[WARN]") || line.contains("[ERROR]")).collect();
        if !warnings.is_empty() {
            report += "\nRecent errors\n";
            report += &warnings[warnings.len().saturating_sub(20)..].join("\n");
        }
        Ok(report)
    })
    .await
}

#[tauri::command]
async fn save_logs(handle: AppHandle, core: Core<'_>, file: PathBuf) -> Reply<()> {
    let version = handle.package_info().version.to_string();
    let log = log_file(&handle)?;
    run(&core, move |core| core.save_logs(&version, &log, &file)).await
}

pub const LOG_NAME: &str = "Gatecrasher";

fn log_file(handle: &AppHandle) -> Reply<PathBuf> {
    Ok(handle.path().app_log_dir().map_err(internal)?.join(format!("{LOG_NAME}.log")))
}

/// The webview's own clipboard needs the click itself, which is over once a report has been made.
#[tauri::command]
fn copy_text(handle: AppHandle, text: String) -> Reply<()> {
    handle.clipboard().write_text(text).map_err(internal)
}

#[tauri::command]
fn open_log(handle: AppHandle) -> Reply<()> {
    let file = log_file(&handle)?;
    let target = if file.is_file() { file } else { handle.path().app_log_dir().map_err(internal)? };
    handle.opener().open_path(target.to_string_lossy(), None::<&str>).map_err(internal)
}

#[tauri::command]
fn open_path(handle: AppHandle, path: PathBuf) -> Reply<()> {
    if !path.exists() {
        return Err(ErrorReport::from(&Error::NotFound(path.display().to_string())));
    }
    handle.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(internal)
}

#[tauri::command]
fn reveal_path(handle: AppHandle, path: PathBuf) -> Reply<()> {
    handle.opener().reveal_item_in_dir(Path::new(&path)).map_err(internal)
}

/// Opens a web page in the person's own browser. Only https links leave the app.
#[tauri::command]
fn open_url(handle: AppHandle, url: String) -> Reply<()> {
    if !url.starts_with("https://") {
        return Err(ErrorReport::from(&Error::Invalid(format!("{url} is not a web link"))));
    }
    handle.opener().open_url(url, None::<&str>).map_err(internal)
}

#[tauri::command]
fn open_workshop(
    handle: AppHandle,
    link: Option<String>,
    search: Option<String>,
    in_steam: bool,
) -> Reply<()> {
    let workshop_id = link
        .as_deref()
        .map(|link| {
            workshop::parse_id(link).ok_or_else(|| ErrorReport::from(&Error::BadLink(link.to_owned())))
        })
        .transpose()?;
    let web_url = match (workshop_id, search.as_deref()) {
        (Some(id), _) => workshop::page_url(id),
        (None, Some(name)) => workshop::search_url(name),
        (None, None) => workshop::browse_url(),
    };
    let opener = handle.opener();
    if in_steam && opener.open_url(workshop::in_steam_client(&web_url, workshop_id), None::<&str>).is_ok() {
        return Ok(());
    }
    opener.open_url(web_url, None::<&str>).map_err(internal)
}

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        boot,
        save_settings,
        usage_report,
        report_usage,
        detect_installs,
        inspect_game_folder,
        add_install,
        remove_game,
        mod_counts,
        game_folders,
        inspect_data_folder,
        set_data_dir,
        set_config_dir,
        add_mod_root,
        remove_mod_root,
        create_mod_root,
        set_write_method,
        set_launch,
        test_writing,
        finish_setup,
        library,
        set_enabled,
        remove_mods,
        apply_fix,
        ignore_finding,
        set_mod_tags,
        set_mod_description,
        set_mod_broken,
        undo,
        activity,
        read_config,
        write_config,
        restore_config,
        inspect_install,
        cancel_install,
        install,
        kept_archive,
        workshop_lookup,
        workshop_item,
        waiting_list,
        add_waiting,
        forget_waiting,
        core_mods,
        download_core_mod,
        cancel_download,
        profiles,
        create_profile,
        rename_profile,
        duplicate_profile,
        delete_profile,
        switch_profile,
        export_profile,
        read_profile_file,
        import_profile,
        play_state,
        launch,
        launch_line_to_paste,
        dismiss_crash,
        reset_settings,
        verify_files,
        find_problem_mod,
        answer_search,
        end_search,
        storage_summary,
        clean_archives,
        restore_recycled,
        empty_recycle,
        backups,
        restore_backup,
        diagnostics,
        copy_text,
        save_logs,
        open_log,
        open_path,
        reveal_path,
        open_url,
        open_workshop,
        updates::check_update,
        updates::install_update,
    ]
}
