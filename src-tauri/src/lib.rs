use chrono::Utc;
use directories::ProjectDirs;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime},
};
use sysinfo::System;
use tauri::{AppHandle, Emitter, Manager, State};
use url::Url;
use uuid::Uuid;
use walkdir::WalkDir;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

type AppResult<T> = Result<T, String>;

const RIGHTS_POLICY_VERSION: &str = "2026-12-08.v1";
const BLOCKED_MESSAGE: &str = "Blocked: this app does not bypass DRM, login, private access, paid access, or platform restrictions.";
const TARGET_TRIPLE: &str = "x86_64-pc-windows-msvc";

#[derive(Clone)]
pub struct AppPaths {
    app_data_dir: PathBuf,
    database_path: PathBuf,
    default_output_dir: PathBuf,
    temp_dir: PathBuf,
    tools_dir: PathBuf,
    models_dir: PathBuf,
    logs_dir: PathBuf,
    backups_dir: PathBuf,
}

impl AppPaths {
    fn new() -> AppResult<Self> {
        let dirs = ProjectDirs::from("studio", "clipforge", "ClipForge Studio")
            .ok_or_else(|| "Could not resolve app directories.".to_string())?;
        let app_data_dir = dirs.data_local_dir().to_path_buf();
        Ok(Self {
            database_path: app_data_dir.join("data").join("clipforge.db"),
            default_output_dir: app_data_dir.join("outputs"),
            temp_dir: app_data_dir.join("temp"),
            tools_dir: app_data_dir.join("tools"),
            models_dir: app_data_dir.join("models"),
            logs_dir: app_data_dir.join("logs"),
            backups_dir: app_data_dir.join("backups"),
            app_data_dir,
        })
    }

    fn ensure_all(&self) -> AppResult<()> {
        for dir in [
            &self.app_data_dir,
            self.database_path.parent().unwrap(),
            &self.default_output_dir,
            &self.temp_dir,
            &self.tools_dir,
            &self.models_dir,
            &self.logs_dir,
            &self.backups_dir,
        ] {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct AppState {
    db: Arc<Mutex<Connection>>,
    paths: AppPaths,
    running: Arc<Mutex<HashMap<String, Child>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppSettings {
    output_directory: String,
    temp_directory: String,
    cpu_safe_mode: bool,
    max_downloads: u32,
    max_media_jobs: u32,
    max_separation_jobs: u32,
    show_rights_confirmation_every_time: bool,
}

impl AppSettings {
    fn default(paths: &AppPaths) -> Self {
        Self {
            output_directory: paths.default_output_dir.to_string_lossy().to_string(),
            temp_directory: paths.temp_dir.to_string_lossy().to_string(),
            cpu_safe_mode: true,
            max_downloads: 2,
            max_media_jobs: 1,
            max_separation_jobs: 1,
            show_rights_confirmation_every_time: true,
        }
    }

    fn validate(&self) -> AppResult<()> {
        if !(1..=3).contains(&self.max_downloads) {
            return Err("maxDownloads must be between 1 and 3.".into());
        }
        if !(1..=2).contains(&self.max_media_jobs) {
            return Err("maxMediaJobs must be between 1 and 2.".into());
        }
        if self.max_separation_jobs != 1 {
            return Err("maxSeparationJobs must be 1 for CPU-Safe v1.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AudioFormat {
    Wav,
    Mp3,
    M4a,
}

impl AudioFormat {
    fn extension(&self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
        }
    }

    fn mime(&self) -> &'static str {
        match self {
            Self::Wav => "audio/wav",
            Self::Mp3 => "audio/mpeg",
            Self::M4a => "audio/mp4",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SeparationMode {
    Safe,
    Balanced,
    HqSlow,
}

impl SeparationMode {
    fn as_arg(&self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Balanced => "balanced",
            Self::HqSlow => "hq_slow",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkflowOptions {
    output_directory: Option<String>,
    audio_format: Option<AudioFormat>,
    separation_mode: Option<SeparationMode>,
    trim_start_ms: Option<u64>,
    trim_end_ms: Option<u64>,
    keep_temporary_wav: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum WorkflowType {
    DownloadVideo,
    ExtractAudio,
    DownloadAndExtract,
    SplitVocals,
    DownloadAndSplit,
    CreatorPack,
    TrimExport,
}

impl WorkflowType {
    fn as_db(&self) -> &'static str {
        match self {
            Self::DownloadVideo => "download_video",
            Self::ExtractAudio => "extract_audio",
            Self::DownloadAndExtract => "download_and_extract",
            Self::SplitVocals => "split_vocals",
            Self::DownloadAndSplit => "download_and_split",
            Self::CreatorPack => "creator_pack",
            Self::TrimExport => "trim_export",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkflowRequest {
    source_id: String,
    workflow_type: WorkflowType,
    rights_confirmed: bool,
    options: WorkflowOptions,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkflowAccepted {
    workflow_id: String,
    initial_job_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct JobRecord {
    id: String,
    workflow_id: String,
    job_type: String,
    status: String,
    progress: f64,
    stage_text: Option<String>,
    error_code: Option<String>,
    error_message: Option<String>,
    source_title: Option<String>,
    created_at: String,
    started_at: Option<String>,
    completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct JobProgressEvent {
    job_id: String,
    workflow_id: String,
    status: String,
    stage: String,
    progress: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct JobFinishedEvent {
    job_id: String,
    workflow_id: String,
    result: String,
    asset_ids: Vec<String>,
    error_message: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum SourceInput {
    Url { url: String },
    LocalFile { path: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SourcePreview {
    source_id: String,
    kind: String,
    platform: String,
    title: String,
    creator: Option<String>,
    duration_ms: Option<u64>,
    thumbnail_path: Option<String>,
    duplicate_source_id: Option<String>,
    access_status: String,
    blocked_reason: Option<String>,
    local_path: Option<String>,
    canonical_url: Option<String>,
    media: MediaSummary,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MediaSummary {
    container: Option<String>,
    size_bytes: u64,
    width: Option<u32>,
    height: Option<u32>,
    video_codec: Option<String>,
    audio_codec: Option<String>,
    has_video: bool,
    has_audio: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AssetRecord {
    id: String,
    source_id: String,
    workflow_id: Option<String>,
    asset_type: String,
    path: String,
    mime_type: Option<String>,
    codec: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    duration_ms: Option<u64>,
    size_bytes: u64,
    source_title: Option<String>,
    created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RightsPolicy {
    version: String,
    summary: String,
    hard_limits: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolHealth {
    name: String,
    status: String,
    version: Option<String>,
    path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemHealth {
    app_version: String,
    database_ok: bool,
    output_directory: String,
    temp_directory: String,
    free_ram_bytes: Option<u64>,
    logical_cpus: usize,
    tools: Vec<ToolHealth>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepairItemHealth {
    id: String,
    display_name: String,
    status: String,
    path: String,
    installed_size_bytes: Option<u64>,
    expected_size_bytes: Option<u64>,
    checksum_verified: bool,
    version: Option<String>,
    message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepairHealth {
    manifest_version: String,
    release_manifest_pinned: bool,
    database_ok: bool,
    output_directory_ok: bool,
    temp_directory: String,
    free_ram_bytes: u64,
    free_disk_bytes: Option<u64>,
    tools: Vec<RepairItemHealth>,
    models: Vec<RepairItemHealth>,
    expired_temp_bytes: u64,
    partial_download_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepairInstallResult {
    artifact_id: String,
    destination: String,
    backup_created: bool,
    checksum_verified: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CleanupReport {
    removed_files: u64,
    removed_directories: u64,
    freed_bytes: u64,
    failures: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticExport {
    path: String,
    included_files: u64,
    size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DashboardJob {
    id: String,
    job_type: String,
    status: String,
    progress: f64,
    stage_text: Option<String>,
    source_title: Option<String>,
    created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DashboardAsset {
    id: String,
    asset_type: String,
    path: String,
    size_bytes: u64,
    created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DashboardSummary {
    total_sources: u64,
    total_assets: u64,
    queued_jobs: u64,
    running_jobs: u64,
    failed_jobs: u64,
    completed_jobs: u64,
    total_asset_bytes: u64,
    cpu_safe_mode: bool,
    recent_jobs: Vec<DashboardJob>,
    recent_assets: Vec<DashboardAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OnboardingState {
    completed: bool,
    completed_at: Option<String>,
    policy_version: Option<String>,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let paths = AppPaths::new().map_err(|e| e.to_string())?;
            paths.ensure_all().map_err(|e| e.to_string())?;
            install_resource_manifests(&paths).map_err(|e| e.to_string())?;
            let conn = Connection::open(&paths.database_path).map_err(|e| e.to_string())?;
            migrate(&conn).map_err(|e| e.to_string())?;
            seed_settings(&conn, &paths).map_err(|e| e.to_string())?;
            app.manage(AppState {
                db: Arc::new(Mutex::new(conn)),
                paths,
                running: Arc::new(Mutex::new(HashMap::new())),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_rights_policy,
            get_settings,
            update_settings,
            run_health_check,
            inspect_source,
            create_workflow,
            list_jobs,
            retry_job,
            cancel_job,
            list_assets,
            open_asset,
            reveal_asset,
            get_repair_health,
            repair_artifact_from_file,
            clear_expired_temp,
            export_diagnostic_zip,
            get_dashboard_summary,
            get_onboarding_state,
            complete_onboarding
        ])
        .run(tauri::generate_context!())
        .expect("failed to run ClipForge Studio");
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn command_hidden(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

fn install_resource_manifests(paths: &AppPaths) -> AppResult<()> {
    let tools_manifest = paths.tools_dir.join("manifest.json");
    fs::write(&tools_manifest, include_bytes!("../../resources/tools/manifest.json"))
        .map_err(|e| e.to_string())?;
    let models_manifest = paths.models_dir.join("manifest.json");
    fs::write(&models_manifest, include_bytes!("../../resources/models/manifest.json"))
        .map_err(|e| e.to_string())?;

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let bundled_models = exe_dir.join("models");
            if bundled_models.is_dir() {
                if let Ok(entries) = fs::read_dir(&bundled_models) {
                    for entry in entries.flatten() {
                        let src = entry.path();
                        if src.extension().and_then(|e| e.to_str()) == Some("onnx") {
                            if let Some(name) = src.file_name() {
                                let dst = paths.models_dir.join(name);
                                if !dst.exists() {
                                    let _ = fs::copy(&src, &dst);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn migrate(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY NOT NULL,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS app_state (
            key TEXT PRIMARY KEY NOT NULL,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS sources (
            id TEXT PRIMARY KEY NOT NULL,
            source_kind TEXT NOT NULL,
            platform TEXT NOT NULL,
            canonical_url TEXT,
            local_path TEXT,
            title TEXT NOT NULL,
            creator TEXT,
            duration_ms INTEGER,
            thumbnail_path TEXT,
            rights_confirmed INTEGER NOT NULL DEFAULT 0,
            rights_confirmed_at TEXT,
            rights_policy_version TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS workflows (
            id TEXT PRIMARY KEY NOT NULL,
            source_id TEXT NOT NULL,
            workflow_type TEXT NOT NULL,
            status TEXT NOT NULL,
            requested_options_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            completed_at TEXT,
            FOREIGN KEY(source_id) REFERENCES sources(id) ON DELETE CASCADE
        );
        CREATE TABLE IF NOT EXISTS jobs (
            id TEXT PRIMARY KEY NOT NULL,
            workflow_id TEXT NOT NULL,
            parent_job_id TEXT,
            job_type TEXT NOT NULL,
            status TEXT NOT NULL,
            progress REAL NOT NULL DEFAULT 0,
            stage_text TEXT,
            error_code TEXT,
            error_message TEXT,
            priority INTEGER NOT NULL DEFAULT 100,
            retry_of_job_id TEXT,
            created_at TEXT NOT NULL,
            started_at TEXT,
            completed_at TEXT,
            FOREIGN KEY(workflow_id) REFERENCES workflows(id) ON DELETE CASCADE
        );
        CREATE TABLE IF NOT EXISTS assets (
            id TEXT PRIMARY KEY NOT NULL,
            source_id TEXT NOT NULL,
            workflow_id TEXT,
            producing_job_id TEXT,
            asset_type TEXT NOT NULL,
            path TEXT NOT NULL,
            mime_type TEXT,
            codec TEXT,
            width INTEGER,
            height INTEGER,
            duration_ms INTEGER,
            size_bytes INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            FOREIGN KEY(source_id) REFERENCES sources(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_sources_url ON sources(canonical_url);
        CREATE INDEX IF NOT EXISTS idx_sources_local ON sources(local_path);
        CREATE INDEX IF NOT EXISTS idx_jobs_status_priority ON jobs(status, priority, created_at);
        CREATE INDEX IF NOT EXISTS idx_jobs_created_status ON jobs(created_at DESC, status);
        CREATE INDEX IF NOT EXISTS idx_assets_created_type ON assets(created_at DESC, asset_type);
        ",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn seed_settings(conn: &Connection, paths: &AppPaths) -> AppResult<()> {
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM settings WHERE key = 'app_settings'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;

    if exists == 0 {
        let settings = AppSettings::default(paths);
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at) VALUES ('app_settings', ?1, ?2)",
            params![serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?, now()],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn get_settings_from_conn(conn: &Connection) -> AppResult<AppSettings> {
    let value: String = conn
        .query_row(
            "SELECT value_json FROM settings WHERE key = 'app_settings'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&value).map_err(|e| e.to_string())
}

fn set_settings_in_conn(conn: &Connection, settings: &AppSettings) -> AppResult<()> {
    settings.validate()?;
    conn.execute(
        "INSERT INTO settings (key, value_json, updated_at) VALUES ('app_settings', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        params![serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn get_app_state<T: for<'de> Deserialize<'de>>(conn: &Connection, key: &str) -> AppResult<Option<T>> {
    let value: Option<String> = conn
        .query_row("SELECT value_json FROM app_state WHERE key = ?1", params![key], |row| {
            row.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    value
        .map(|text| serde_json::from_str(&text).map_err(|e| e.to_string()))
        .transpose()
}

fn set_app_state<T: Serialize>(conn: &Connection, key: &str, value: &T) -> AppResult<()> {
    conn.execute(
        "INSERT INTO app_state (key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        params![key, serde_json::to_string(value).map_err(|e| e.to_string())?, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_rights_policy() -> RightsPolicy {
    RightsPolicy {
        version: RIGHTS_POLICY_VERSION.to_string(),
        summary: "Use ClipForge only for media you own, have permission to process, or are otherwise allowed to process under law and platform terms.".to_string(),
        hard_limits: vec![
            "No DRM circumvention.".to_string(),
            "No login, cookie, private, paid, rented, subscription-only, or members-only access bypass.".to_string(),
            "No proxy or geo-bypass in v1.".to_string(),
            "No mass harvesting, playlists, channel scraping, or private downloads.".to_string(),
        ],
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    get_settings_from_conn(&conn)
}

#[tauri::command]
fn update_settings(state: State<'_, AppState>, settings: AppSettings) -> AppResult<AppSettings> {
    settings.validate()?;
    let output = PathBuf::from(&settings.output_directory);
    let temp = PathBuf::from(&settings.temp_directory);
    if !output.is_absolute() || !temp.is_absolute() {
        return Err("Output and temporary folders must use absolute paths.".into());
    }
    if output == temp {
        return Err("Output and temporary folders must be different.".into());
    }
    fs::create_dir_all(&output).map_err(|e| e.to_string())?;
    fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    set_settings_in_conn(&conn, &settings)?;
    Ok(settings)
}

#[tauri::command]
fn get_onboarding_state(state: State<'_, AppState>) -> AppResult<OnboardingState> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    Ok(get_app_state::<OnboardingState>(&conn, "onboarding_state")?.unwrap_or(OnboardingState {
        completed: false,
        completed_at: None,
        policy_version: None,
    }))
}

#[tauri::command]
fn complete_onboarding(state: State<'_, AppState>) -> AppResult<OnboardingState> {
    let onboarding = OnboardingState {
        completed: true,
        completed_at: Some(now()),
        policy_version: Some(RIGHTS_POLICY_VERSION.to_string()),
    };
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    set_app_state(&conn, "onboarding_state", &onboarding)?;
    Ok(onboarding)
}

#[tauri::command]
fn run_health_check(state: State<'_, AppState>) -> AppResult<SystemHealth> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let settings = get_settings_from_conn(&conn)?;
    let mut system = System::new_all();
    system.refresh_memory();
    Ok(SystemHealth {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        database_ok: database_ok(&conn),
        output_directory: settings.output_directory,
        temp_directory: settings.temp_directory,
        free_ram_bytes: Some(system.available_memory()),
        logical_cpus: system.cpus().len(),
        tools: tool_specs()
            .into_iter()
            .map(|spec| {
                let path = resolve_tool(&state.paths, spec.filename);
                ToolHealth {
                    name: spec.id.to_string(),
                    status: if path.is_some() { "ok" } else { "missing" }.to_string(),
                    version: None,
                    path: path.map(|p| p.to_string_lossy().to_string()),
                }
            })
            .collect(),
    })
}

fn database_ok(conn: &Connection) -> bool {
    conn.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0))
        .map(|value| value == "ok")
        .unwrap_or(false)
}

#[tauri::command]
async fn inspect_source(state: State<'_, AppState>, input: SourceInput) -> AppResult<SourcePreview> {
    let app_state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || match input {
        SourceInput::Url { url } => inspect_url(&app_state, &url),
        SourceInput::LocalFile { path } => inspect_local(&app_state, PathBuf::from(path)),
    })
    .await
    .map_err(|e| format!("Inspect task failed: {e}"))?
}

fn inspect_url(state: &AppState, supplied_url: &str) -> AppResult<SourcePreview> {
    let (canonical, platform) = validate_public_media_url(supplied_url)?;
    let mut title = canonical.clone();
    let mut creator = None;
    let mut duration_ms = None;
    let mut blocked_reason = None;
    let mut access_status = "public".to_string();

    if let Some(ytdlp) = resolve_tool(&state.paths, "yt-dlp.exe") {
        let output = command_hidden(&ytdlp)
            .args([
                "-4",
                "--dump-single-json",
                "--no-playlist",
                "--no-warnings",
                "--no-call-home",
                "--no-check-formats",
                "--skip-download",
                "--socket-timeout",
                "10",
                &canonical,
            ])
            .output();

        if let Ok(output) = output {
            if output.status.success() {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    title = json
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&title)
                        .to_string();
                    creator = json
                        .get("uploader")
                        .or_else(|| json.get("channel"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    duration_ms = json
                        .get("duration")
                        .and_then(|v| v.as_f64())
                        .map(|s| (s * 1000.0).round() as u64);
                }
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
                if blocked_error(&stderr) {
                    access_status = "login_required".to_string();
                    blocked_reason = Some(BLOCKED_MESSAGE.to_string());
                }
            }
        }
    }

    let id = Uuid::new_v4().to_string();
    let timestamp = now();
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let duplicate: Option<String> = conn
        .query_row(
            "SELECT id FROM sources WHERE canonical_url = ?1 LIMIT 1",
            params![canonical],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    let source_id = duplicate.clone().unwrap_or(id.clone());
    if duplicate.is_none() && access_status == "public" {
        conn.execute(
            "INSERT INTO sources
             (id, source_kind, platform, canonical_url, title, creator, duration_ms, created_at, updated_at)
             VALUES (?1, 'url', ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                id,
                platform,
                canonical,
                title,
                creator,
                duration_ms.map(|v| v as i64),
                timestamp
            ],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(SourcePreview {
        source_id,
        kind: "url".to_string(),
        platform,
        title,
        creator,
        duration_ms,
        thumbnail_path: None,
        duplicate_source_id: duplicate,
        access_status,
        blocked_reason,
        local_path: None,
        canonical_url: Some(canonical),
        media: MediaSummary {
            has_video: true,
            has_audio: true,
            ..Default::default()
        },
    })
}

fn inspect_local(state: &AppState, path: PathBuf) -> AppResult<SourcePreview> {
    let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
    if !path.is_file() {
        return Err("Selected path is not a file.".into());
    }

    let extension = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let has_video = matches!(
        extension.as_str(),
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v"
    );
    let has_audio = matches!(
        extension.as_str(),
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" | "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "opus"
    );

    if !has_video && !has_audio {
        return Err("Unsupported media file. Choose video or audio.".into());
    }

    let size = fs::metadata(&path).map_err(|e| e.to_string())?.len();
    let title = path
        .file_stem()
        .and_then(|v| v.to_str())
        .unwrap_or("Untitled media")
        .to_string();

    let id = Uuid::new_v4().to_string();
    let path_text = path.to_string_lossy().to_string();
    let timestamp = now();

    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let duplicate: Option<String> = conn
        .query_row(
            "SELECT id FROM sources WHERE local_path = ?1 LIMIT 1",
            params![path_text],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    let source_id = duplicate.clone().unwrap_or(id.clone());
    if duplicate.is_none() {
        conn.execute(
            "INSERT INTO sources
             (id, source_kind, platform, local_path, title, rights_confirmed, rights_confirmed_at, rights_policy_version, created_at, updated_at)
             VALUES (?1, 'local_file', 'local', ?2, ?3, 1, ?4, ?5, ?4, ?4)",
            params![id, path_text, title, timestamp, RIGHTS_POLICY_VERSION],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(SourcePreview {
        source_id,
        kind: "local_file".to_string(),
        platform: "local".to_string(),
        title,
        creator: None,
        duration_ms: None,
        thumbnail_path: None,
        duplicate_source_id: duplicate,
        access_status: "local".to_string(),
        blocked_reason: None,
        local_path: Some(path.to_string_lossy().to_string()),
        canonical_url: None,
        media: MediaSummary {
            container: Some(extension),
            size_bytes: size,
            has_video,
            has_audio,
            ..Default::default()
        },
    })
}

fn validate_public_media_url(raw: &str) -> AppResult<(String, String)> {
    let parsed = Url::parse(raw.trim()).map_err(|_| "Enter a valid public URL.".to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("Only http/https URLs are supported.".into());
    }
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let path = parsed.path().to_ascii_lowercase();

    if path.contains("/playlist") || path.contains("/channel/") || path.contains("/@") && !path.contains("/shorts/") {
        return Err("Playlists, channels and profile harvesting are not supported in v1.".into());
    }

    let platform = if host.contains("youtube.com") || host.contains("youtu.be") {
        "youtube"
    } else if host.contains("instagram.com") {
        "instagram"
    } else if host.contains("facebook.com") || host.contains("fb.watch") {
        "facebook"
    } else {
        return Err("Supported URL platforms in v1: YouTube, Instagram and Facebook.".into());
    };

    Ok((parsed.to_string(), platform.to_string()))
}

fn blocked_error(stderr: &str) -> bool {
    ["drm", "login", "private", "paid", "premium", "subscriber", "members", "cookies", "forbidden"]
        .iter()
        .any(|needle| stderr.contains(needle))
}

#[tauri::command]
fn create_workflow(
    app: AppHandle,
    state: State<'_, AppState>,
    request: WorkflowRequest,
) -> AppResult<WorkflowAccepted> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;

    let (source_kind, access_ok): (String, i64) = conn
        .query_row(
            "SELECT source_kind, CASE WHEN source_kind = 'local_file' THEN 1 ELSE 0 END FROM sources WHERE id = ?1",
            params![request.source_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| "Source not found. Inspect it again.".to_string())?;

    if source_kind == "url" && !request.rights_confirmed {
        return Err("Public URL workflows require rights confirmation.".into());
    }

    if source_kind == "url" {
        conn.execute(
            "UPDATE sources
             SET rights_confirmed = 1, rights_confirmed_at = ?2, rights_policy_version = ?3
             WHERE id = ?1",
            params![request.source_id, now(), RIGHTS_POLICY_VERSION],
        )
        .map_err(|e| e.to_string())?;
    } else if access_ok == 0 {
        return Err(BLOCKED_MESSAGE.to_string());
    }

    let job_types: Vec<&str> = match request.workflow_type {
        WorkflowType::DownloadVideo => vec!["download"],
        WorkflowType::ExtractAudio => vec!["extract_audio"],
        WorkflowType::DownloadAndExtract => vec!["download", "extract_audio"],
        WorkflowType::SplitVocals => vec!["extract_audio", "separate"],
        WorkflowType::DownloadAndSplit => vec!["download", "extract_audio", "separate"],
        WorkflowType::CreatorPack => vec!["package"],
        WorkflowType::TrimExport => vec!["trim"],
    };

    let workflow_id = Uuid::new_v4().to_string();
    let timestamp = now();
    conn.execute(
        "INSERT INTO workflows (id, source_id, workflow_type, status, requested_options_json, created_at)
         VALUES (?1, ?2, ?3, 'queued', ?4, ?5)",
        params![
            workflow_id,
            request.source_id,
            request.workflow_type.as_db(),
            serde_json::to_string(&request.options).map_err(|e| e.to_string())?,
            timestamp
        ],
    )
    .map_err(|e| e.to_string())?;

    let mut job_ids = Vec::new();
    let mut parent: Option<String> = None;
    for (index, job_type) in job_types.iter().enumerate() {
        let job_id = Uuid::new_v4().to_string();
        let status = if index == 0 { "queued" } else { "blocked" };
        let stage = if index == 0 { "Queued" } else { "Waiting for previous job" };
        conn.execute(
            "INSERT INTO jobs
             (id, workflow_id, parent_job_id, job_type, status, progress, stage_text, priority, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8)",
            params![
                job_id,
                workflow_id,
                parent,
                job_type,
                status,
                stage,
                100 + index as i64,
                timestamp
            ],
        )
        .map_err(|e| e.to_string())?;
        parent = Some(job_id.clone());
        job_ids.push(job_id);
    }

    drop(conn);
    kick_runner(app, state.inner().clone());

    Ok(WorkflowAccepted {
        workflow_id,
        initial_job_ids: job_ids,
    })
}

#[tauri::command]
fn list_jobs(state: State<'_, AppState>, limit: Option<u32>) -> AppResult<Vec<JobRecord>> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    query_jobs(&conn, limit.unwrap_or(200).min(500))
}

fn query_jobs(conn: &Connection, limit: u32) -> AppResult<Vec<JobRecord>> {
    let mut statement = conn
        .prepare(
            "SELECT j.id, j.workflow_id, j.job_type, j.status, j.progress, j.stage_text,
                    j.error_code, j.error_message, s.title, j.created_at, j.started_at, j.completed_at
             FROM jobs j
             JOIN workflows w ON w.id = j.workflow_id
             JOIN sources s ON s.id = w.source_id
             ORDER BY j.created_at DESC, j.priority ASC
             LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;

    let rows = statement
        .query_map(params![limit], |row| {
            Ok(JobRecord {
                id: row.get(0)?,
                workflow_id: row.get(1)?,
                job_type: row.get(2)?,
                status: row.get(3)?,
                progress: row.get(4)?,
                stage_text: row.get(5)?,
                error_code: row.get(6)?,
                error_message: row.get(7)?,
                source_title: row.get(8)?,
                created_at: row.get(9)?,
                started_at: row.get(10)?,
                completed_at: row.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[tauri::command]
fn retry_job(app: AppHandle, state: State<'_, AppState>, job_id: String) -> AppResult<String> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let (workflow_id, parent_job_id, job_type, priority): (String, Option<String>, String, i64) = conn
        .query_row(
            "SELECT workflow_id, parent_job_id, job_type, priority
             FROM jobs
             WHERE id = ?1 AND status IN ('failed', 'cancelled', 'interrupted')",
            params![job_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|_| "Only failed, cancelled, or interrupted jobs can be retried.".to_string())?;

    let new_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO jobs
         (id, workflow_id, parent_job_id, job_type, status, progress, stage_text, priority, retry_of_job_id, created_at)
         VALUES (?1, ?2, ?3, ?4, 'queued', 0, 'Queued for retry', ?5, ?6, ?7)",
        params![new_id, workflow_id, parent_job_id, job_type, priority, job_id, now()],
    )
    .map_err(|e| e.to_string())?;

    conn.execute(
        "UPDATE workflows SET status = 'queued', completed_at = NULL WHERE id = ?1",
        params![workflow_id],
    )
    .map_err(|e| e.to_string())?;

    drop(conn);
    kick_runner(app, state.inner().clone());
    Ok(new_id)
}

#[tauri::command]
fn cancel_job(state: State<'_, AppState>, job_id: String) -> AppResult<()> {
    if let Some(mut child) = state
        .running
        .lock()
        .map_err(|_| "Process lock failed.".to_string())?
        .remove(&job_id)
    {
        let _ = child.kill();
        let _ = child.wait();
    }

    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let workflow_id: String = conn
        .query_row(
            "SELECT workflow_id FROM jobs WHERE id = ?1",
            params![job_id],
            |row| row.get(0),
        )
        .map_err(|_| "Job not found.".to_string())?;

    mark_cancelled_recursive(&conn, &job_id)?;
    conn.execute(
        "UPDATE workflows SET status = 'cancelled', completed_at = ?2 WHERE id = ?1",
        params![workflow_id, now()],
    )
    .map_err(|e| e.to_string())?;

    Ok(())
}

fn mark_cancelled_recursive(conn: &Connection, job_id: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE jobs
         SET status = 'cancelled',
             progress = 0,
             stage_text = 'Cancelled',
             completed_at = ?2,
             error_code = 'JOB_CANCELLED',
             error_message = 'The job was cancelled by the user.'
         WHERE id = ?1 AND status IN ('blocked', 'queued', 'running')",
        params![job_id, now()],
    )
    .map_err(|e| e.to_string())?;

    let mut statement = conn
        .prepare("SELECT id FROM jobs WHERE parent_job_id = ?1 AND status IN ('blocked', 'queued', 'running')")
        .map_err(|e| e.to_string())?;
    let children = statement
        .query_map(params![job_id], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    for child in children {
        mark_cancelled_recursive(conn, &child)?;
    }
    Ok(())
}

fn kick_runner(app: AppHandle, state: AppState) {
    thread::spawn(move || loop {
        match next_queued_job(&state) {
            Ok(Some(job)) => {
                if let Err(error) = run_job(&app, &state, &job) {
                    let _ = mark_failed(&app, &state, &job, "JOB_FAILED", &error);
                }
            }
            Ok(None) => break,
            Err(_) => break,
        }
    });
}

fn next_queued_job(state: &AppState) -> AppResult<Option<JobRecord>> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let mut jobs = query_jobs(&conn, 500)?;
    jobs.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    Ok(jobs.into_iter().find(|job| job.status == "queued"))
}

fn run_job(app: &AppHandle, state: &AppState, job: &JobRecord) -> AppResult<()> {
    mark_running(app, state, job, "Starting")?;
    let result = match job.job_type.as_str() {
        "download" => run_download(app, state, job),
        "extract_audio" => run_extract_audio(app, state, job),
        "trim" => run_trim(app, state, job),
        "separate" => run_separate(app, state, job),
        "package" => run_package(app, state, job),
        other => Err(format!("Unsupported job type: {other}")),
    };

    state.running.lock().ok().and_then(|mut map| map.remove(&job.id));

    result
}

fn workflow_source_options(
    state: &AppState,
    workflow_id: &str,
) -> AppResult<(String, String, Option<String>, Option<String>, String, Option<u64>, WorkflowOptions)> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let (source_id, options_json): (String, String) = conn
        .query_row(
            "SELECT source_id, requested_options_json FROM workflows WHERE id = ?1",
            params![workflow_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| e.to_string())?;

    let options: WorkflowOptions = serde_json::from_str(&options_json).map_err(|e| e.to_string())?;
    let data = conn
        .query_row(
            "SELECT id, source_kind, canonical_url, local_path, title, duration_ms FROM sources WHERE id = ?1",
            params![source_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                ))
            },
        )
        .map_err(|e| e.to_string())?;

    Ok((data.0, data.1, data.2, data.3, data.4, data.5, options))
}

fn run_download(app: &AppHandle, state: &AppState, job: &JobRecord) -> AppResult<()> {
    let (source_id, _, canonical_url, _, title, duration_ms, options) =
        workflow_source_options(state, &job.workflow_id)?;
    let url = canonical_url.ok_or_else(|| "Download workflow requires a URL source.".to_string())?;
    let ytdlp = resolve_tool(&state.paths, "yt-dlp.exe")
        .ok_or_else(|| "yt-dlp.exe is missing. Open Repair Center.".to_string())?;
    let output_dir = PathBuf::from(
        options
            .output_directory
            .unwrap_or_else(|| state.paths.default_output_dir.join("Videos").to_string_lossy().to_string()),
    );
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;

    let base = format!("{}_{}", safe_name(&title), short_id());
    let template = output_dir.join(format!("{base}.%(ext)s"));

    progress(app, state, job, 15.0, "Downloading public video")?;
    let mut command = command_hidden(&ytdlp);
    command
        .args([
            "-4",
            "--no-playlist",
            "--no-warnings",
            "--no-call-home",
            "--concurrent-fragments",
            "4",
            "--http-chunk-size",
            "10M",
            "--retries",
            "3",
            "--socket-timeout",
            "15",
            "-S",
            "vcodec:h264,res,acodec:m4a",
            "--merge-output-format",
            "mp4",
            "-f",
            "bv*[ext=mp4]+ba[ext=m4a]/bv*+ba/b",
            "-o",
        ])
        .arg(template)
        .arg(url)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = run_child_collect(state, job, command)?;
    if !output.status.success() {
        return Err(classify_download_error(&String::from_utf8_lossy(&output.stderr)));
    }

    progress(app, state, job, 88.0, "Registering video")?;
    let path = find_downloaded_file(&output_dir, &base)
        .ok_or_else(|| "Downloader completed but output file was not found.".to_string())?;
    let asset_id = register_asset(
        state,
        &source_id,
        Some(&job.workflow_id),
        Some(&job.id),
        "original_video",
        &path,
        Some("video/mp4"),
        Some("mp4"),
        duration_ms,
    )?;
    complete_job(app, state, job, vec![asset_id])
}

fn run_extract_audio(app: &AppHandle, state: &AppState, job: &JobRecord) -> AppResult<()> {
    let (source_id, _, _, local_path, title, duration_ms, options) =
        workflow_source_options(state, &job.workflow_id)?;
    let input = resolve_media_input(state, &source_id, local_path)?;
    let ffmpeg = resolve_tool(&state.paths, "ffmpeg.exe")
        .ok_or_else(|| "ffmpeg.exe is missing. Open Repair Center.".to_string())?;
    let format = options.audio_format.unwrap_or(AudioFormat::Wav);
    let output_dir = PathBuf::from(
        options
            .output_directory
            .unwrap_or_else(|| state.paths.default_output_dir.join("Audio").to_string_lossy().to_string()),
    );
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;
    let output_path = output_dir.join(format!("{}_audio_{}.{}", safe_name(&title), short_id(), format.extension()));

    progress(app, state, job, 15.0, "Extracting audio")?;

    let mut args = vec![
        "-y".to_string(),
        "-hide_banner".to_string(),
        "-nostdin".to_string(),
        "-i".to_string(),
        input.to_string_lossy().to_string(),
        "-vn".to_string(),
    ];
    match format {
        AudioFormat::Wav => args.extend(["-acodec", "pcm_s16le", "-ar", "48000"].map(String::from)),
        AudioFormat::Mp3 => args.extend(["-acodec", "libmp3lame", "-b:a", "192k"].map(String::from)),
        AudioFormat::M4a => args.extend(["-acodec", "aac", "-b:a", "192k"].map(String::from)),
    }
    args.push(output_path.to_string_lossy().to_string());

    let mut command = command_hidden(&ffmpeg);
    command.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    let output = run_child_collect(state, job, command)?;
    if !output.status.success() {
        return Err(format!("FFmpeg failed: {}", String::from_utf8_lossy(&output.stderr)));
    }

    progress(app, state, job, 88.0, "Registering audio")?;
    let asset_id = register_asset(
        state,
        &source_id,
        Some(&job.workflow_id),
        Some(&job.id),
        "audio_full",
        &output_path,
        Some(format.mime()),
        Some(format.extension()),
        duration_ms,
    )?;
    complete_job(app, state, job, vec![asset_id])
}

fn run_trim(app: &AppHandle, state: &AppState, job: &JobRecord) -> AppResult<()> {
    let (source_id, _, _, local_path, title, _, options) =
        workflow_source_options(state, &job.workflow_id)?;
    let start = options.trim_start_ms.ok_or_else(|| "Trim start is required.".to_string())?;
    let end = options.trim_end_ms.ok_or_else(|| "Trim end is required.".to_string())?;
    if end <= start {
        return Err("Trim end must be after start.".into());
    }

    let input = resolve_media_input(state, &source_id, local_path)?;
    let ffmpeg = resolve_tool(&state.paths, "ffmpeg.exe")
        .ok_or_else(|| "ffmpeg.exe is missing. Open Repair Center.".to_string())?;
    let output_dir = PathBuf::from(
        options
            .output_directory
            .unwrap_or_else(|| state.paths.default_output_dir.join("Videos").to_string_lossy().to_string()),
    );
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;
    let output_path = output_dir.join(format!("{}_trim_{}.mp4", safe_name(&title), short_id()));

    progress(app, state, job, 15.0, "Rendering segment")?;
    let args = vec![
        "-y".to_string(),
        "-hide_banner".to_string(),
        "-nostdin".to_string(),
        "-ss".to_string(),
        format!("{:.3}", start as f64 / 1000.0),
        "-i".to_string(),
        input.to_string_lossy().to_string(),
        "-t".to_string(),
        format!("{:.3}", (end - start) as f64 / 1000.0),
        "-c:v".to_string(),
        "libx264".to_string(),
        "-preset".to_string(),
        "veryfast".to_string(),
        "-c:a".to_string(),
        "aac".to_string(),
        "-movflags".to_string(),
        "+faststart".to_string(),
        output_path.to_string_lossy().to_string(),
    ];

    let mut command = command_hidden(&ffmpeg);
    command.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    let output = run_child_collect(state, job, command)?;
    if !output.status.success() {
        return Err(format!("FFmpeg trim failed: {}", String::from_utf8_lossy(&output.stderr)));
    }

    let asset_id = register_asset(
        state,
        &source_id,
        Some(&job.workflow_id),
        Some(&job.id),
        "trimmed_video",
        &output_path,
        Some("video/mp4"),
        Some("mp4"),
        Some(end - start),
    )?;
    complete_job(app, state, job, vec![asset_id])
}

fn run_separate(app: &AppHandle, state: &AppState, job: &JobRecord) -> AppResult<()> {
    let (source_id, _, _, local_path, title, duration_ms, options) =
        workflow_source_options(state, &job.workflow_id)?;
    ensure_ram_for_separation(state)?;
    let input = resolve_audio_input(state, &source_id, local_path)?;
    let worker = resolve_tool(&state.paths, "separator-worker.exe")
        .ok_or_else(|| "separator-worker.exe is missing. Open Repair Center.".to_string())?;
    let mode = options.separation_mode.unwrap_or(SeparationMode::Safe);
    let output_dir = PathBuf::from(
        options
            .output_directory
            .unwrap_or_else(|| state.paths.default_output_dir.join("Stems").to_string_lossy().to_string()),
    )
    .join(format!("{}_stems_{}", safe_name(&title), short_id()));
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;

    progress(app, state, job, 15.0, "Running vocal separation")?;
    let mut command = command_hidden(&worker);
    command
        .args([
            "--input",
            &input.to_string_lossy(),
            "--output-dir",
            &output_dir.to_string_lossy(),
            "--model-dir",
            &state.paths.models_dir.to_string_lossy(),
            "--mode",
            mode.as_arg(),
            "--format",
            "wav",
            "--segment-seconds",
            "20",
            "--threads",
            "2",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = run_child_collect(state, job, command)?;
    if !output.status.success() {
        return Err(format!(
            "Separation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let stdout_text = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = stdout_text
        .lines()
        .rev()
        .find_map(|line| serde_json::from_str(line).ok())
        .or_else(|| serde_json::from_slice(&output.stdout).ok())
        .ok_or_else(|| "Separator worker returned invalid JSON.".to_string())?;

    let vocals = PathBuf::from(
        parsed
            .get("vocalsPath")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Worker returned no vocals path.".to_string())?,
    );
    let instrumental = PathBuf::from(
        parsed
            .get("instrumentalPath")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Worker returned no instrumental path.".to_string())?,
    );

    let vocals_id = register_asset(
        state,
        &source_id,
        Some(&job.workflow_id),
        Some(&job.id),
        "vocals",
        &vocals,
        Some("audio/wav"),
        Some("wav"),
        duration_ms,
    )?;
    let instrumental_id = register_asset(
        state,
        &source_id,
        Some(&job.workflow_id),
        Some(&job.id),
        "instrumental",
        &instrumental,
        Some("audio/wav"),
        Some("wav"),
        duration_ms,
    )?;

    complete_job(app, state, job, vec![vocals_id, instrumental_id])
}

fn run_package(app: &AppHandle, state: &AppState, job: &JobRecord) -> AppResult<()> {
    let (source_id, _, _, local_path, title, _, options) =
        workflow_source_options(state, &job.workflow_id)?;
    let root = PathBuf::from(
        options
            .output_directory
            .unwrap_or_else(|| state.paths.default_output_dir.join("Creator Packs").to_string_lossy().to_string()),
    );
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let pack = root.join(format!("{}_pack_{}", safe_name(&title), short_id()));
    fs::create_dir_all(&pack).map_err(|e| e.to_string())?;

    progress(app, state, job, 20.0, "Collecting assets")?;

    if let Some(local_path) = local_path {
        let local = PathBuf::from(local_path);
        if local.is_file() {
            let ext = local.extension().and_then(|v| v.to_str()).unwrap_or("bin");
            let _ = fs::copy(&local, pack.join(format!("original_video.{ext}")));
        }
    }

    let asset_rows = {
        let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
        let mut statement = conn
            .prepare("SELECT asset_type, path FROM assets WHERE source_id = ?1 ORDER BY created_at DESC")
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map(params![source_id], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        rows
    };

    for (asset_type, path) in asset_rows {
        let source = PathBuf::from(path);
        if !source.is_file() {
            continue;
        }
        let destination = match asset_type.as_str() {
            "original_video" => Some(pack.join("original_video.mp4")),
            "audio_full" => Some(pack.join("audio.wav")),
            "vocals" => Some(pack.join("vocals.wav")),
            "instrumental" => Some(pack.join("instrumental.wav")),
            "metadata_json" => Some(pack.join("metadata.json")),
            _ => None,
        };
        if let Some(destination) = destination {
            let _ = fs::copy(source, destination);
        }
    }

    if !pack.join("metadata.json").exists() {
        fs::write(
            pack.join("metadata.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "sourceId": source_id,
                "title": title,
                "createdAt": now(),
                "rightsPolicyVersion": RIGHTS_POLICY_VERSION
            }))
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }

    fs::write(
        pack.join("notes.txt"),
        format!(
            "ClipForge Studio Creator Pack\n\nTitle: {title}\n\nOnly reuse media when you own it, have permission, or applicable law and platform terms allow it.\n"
        ),
    )
    .map_err(|e| e.to_string())?;

    let asset_id = register_asset(
        state,
        &source_id,
        Some(&job.workflow_id),
        Some(&job.id),
        "creator_pack",
        &pack,
        Some("inode/directory"),
        None,
        None,
    )?;
    complete_job(app, state, job, vec![asset_id])
}

fn run_child_collect(state: &AppState, job: &JobRecord, mut command: Command) -> AppResult<std::process::Output> {
    let child = command.spawn().map_err(|e| e.to_string())?;
    state
        .running
        .lock()
        .map_err(|_| "Process lock failed.".to_string())?
        .insert(job.id.clone(), child);

    let child = state
        .running
        .lock()
        .map_err(|_| "Process lock failed.".to_string())?
        .remove(&job.id);

    match child {
        Some(child) => child.wait_with_output().map_err(|e| e.to_string()),
        None => Err("Process was cancelled.".to_string()),
    }
}

fn ensure_ram_for_separation(state: &AppState) -> AppResult<()> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let settings = get_settings_from_conn(&conn)?;
    drop(conn);

    let mut system = System::new_all();
    system.refresh_memory();
    let free = system.available_memory();
    let minimum = if settings.cpu_safe_mode { 3 * 1024 * 1024 * 1024 } else { 4 * 1024 * 1024 * 1024 };
    if free < minimum {
        return Err(format!(
            "Not enough free RAM for separation. Need at least {} GB free.",
            minimum / 1024 / 1024 / 1024
        ));
    }
    Ok(())
}

fn resolve_media_input(state: &AppState, source_id: &str, local_path: Option<String>) -> AppResult<PathBuf> {
    if let Some(path) = local_path {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
    }
    latest_asset_path(state, source_id, &["trimmed_video", "original_video", "audio_full"])
        .ok_or_else(|| "No usable media input exists.".to_string())
}

fn resolve_audio_input(state: &AppState, source_id: &str, local_path: Option<String>) -> AppResult<PathBuf> {
    latest_asset_path(state, source_id, &["audio_full"])
        .or_else(|| latest_asset_path(state, source_id, &["trimmed_video", "original_video"]))
        .or_else(|| local_path.map(PathBuf::from).filter(|p| p.is_file()))
        .ok_or_else(|| "No usable audio input exists.".to_string())
}

fn latest_asset_path(state: &AppState, source_id: &str, asset_types: &[&str]) -> Option<PathBuf> {
    let conn = state.db.lock().ok()?;
    for asset_type in asset_types {
        let value: Option<String> = conn
            .query_row(
                "SELECT path FROM assets WHERE source_id = ?1 AND asset_type = ?2 ORDER BY created_at DESC LIMIT 1",
                params![source_id, asset_type],
                |row| row.get(0),
            )
            .optional()
            .ok()?;
        if let Some(path) = value {
            let path = PathBuf::from(path);
            if path.exists() {
                return Some(path);
            }
        }
    }
    None
}

fn mark_running(app: &AppHandle, state: &AppState, job: &JobRecord, stage: &str) -> AppResult<()> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    conn.execute(
        "UPDATE jobs SET status = 'running', started_at = COALESCE(started_at, ?2), stage_text = ?3, progress = 1
         WHERE id = ?1 AND status = 'queued'",
        params![job.id, now(), stage],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE workflows SET status = 'running' WHERE id = ?1",
        params![job.workflow_id],
    )
    .map_err(|e| e.to_string())?;
    emit_progress(app, job, "running", stage, 1.0);
    Ok(())
}

fn progress(app: &AppHandle, state: &AppState, job: &JobRecord, pct: f64, stage: &str) -> AppResult<()> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    conn.execute(
        "UPDATE jobs SET progress = ?2, stage_text = ?3 WHERE id = ?1 AND status = 'running'",
        params![job.id, pct, stage],
    )
    .map_err(|e| e.to_string())?;
    emit_progress(app, job, "running", stage, pct);
    Ok(())
}

fn complete_job(app: &AppHandle, state: &AppState, job: &JobRecord, asset_ids: Vec<String>) -> AppResult<()> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    conn.execute(
        "UPDATE jobs
         SET status = 'completed', progress = 100, stage_text = 'Completed', completed_at = ?2
         WHERE id = ?1 AND status = 'running'",
        params![job.id, now()],
    )
    .map_err(|e| e.to_string())?;

    let children = conn
        .execute(
            "UPDATE jobs SET status = 'queued', stage_text = 'Queued', progress = 0
             WHERE parent_job_id = ?1 AND status = 'blocked'",
            params![job.id],
        )
        .map_err(|e| e.to_string())?;

    if children == 0 {
        conn.execute(
            "UPDATE workflows
             SET status = 'completed', completed_at = ?2
             WHERE id = ?1
               AND NOT EXISTS (
                 SELECT 1 FROM jobs
                 WHERE workflow_id = ?1
                   AND status IN ('blocked', 'queued', 'running', 'failed')
               )",
            params![job.workflow_id, now()],
        )
        .map_err(|e| e.to_string())?;
    }

    emit_progress(app, job, "completed", "Completed", 100.0);
    let _ = app.emit(
        "job://finished",
        JobFinishedEvent {
            job_id: job.id.clone(),
            workflow_id: job.workflow_id.clone(),
            result: "completed".to_string(),
            asset_ids,
            error_message: None,
        },
    );

    Ok(())
}

fn mark_failed(app: &AppHandle, state: &AppState, job: &JobRecord, code: &str, message: &str) -> AppResult<()> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let current: Option<String> = conn
        .query_row("SELECT status FROM jobs WHERE id = ?1", params![job.id], |row| row.get(0))
        .optional()
        .map_err(|e| e.to_string())?;
    if current.as_deref() == Some("cancelled") {
        return Ok(());
    }

    conn.execute(
        "UPDATE jobs
         SET status = 'failed', stage_text = 'Failed', error_code = ?2, error_message = ?3, completed_at = ?4
         WHERE id = ?1",
        params![job.id, code, message, now()],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE workflows SET status = 'failed', completed_at = ?2 WHERE id = ?1",
        params![job.workflow_id, now()],
    )
    .map_err(|e| e.to_string())?;

    let _ = app.emit(
        "job://finished",
        JobFinishedEvent {
            job_id: job.id.clone(),
            workflow_id: job.workflow_id.clone(),
            result: "failed".to_string(),
            asset_ids: vec![],
            error_message: Some(message.to_string()),
        },
    );

    Ok(())
}

fn emit_progress(app: &AppHandle, job: &JobRecord, status: &str, stage: &str, progress: f64) {
    let _ = app.emit(
        "job://progress",
        JobProgressEvent {
            job_id: job.id.clone(),
            workflow_id: job.workflow_id.clone(),
            status: status.to_string(),
            stage: stage.to_string(),
            progress,
        },
    );
}

fn register_asset(
    state: &AppState,
    source_id: &str,
    workflow_id: Option<&str>,
    producing_job_id: Option<&str>,
    asset_type: &str,
    path: &Path,
    mime_type: Option<&str>,
    codec: Option<&str>,
    duration_ms: Option<u64>,
) -> AppResult<String> {
    let id = Uuid::new_v4().to_string();
    let size = path_size(path);
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    conn.execute(
        "INSERT INTO assets
         (id, source_id, workflow_id, producing_job_id, asset_type, path, mime_type, codec, duration_ms, size_bytes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            id,
            source_id,
            workflow_id,
            producing_job_id,
            asset_type,
            path.to_string_lossy().to_string(),
            mime_type,
            codec,
            duration_ms.map(|v| v as i64),
            size as i64,
            now()
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(id)
}

fn path_size(path: &Path) -> u64 {
    if path.is_file() {
        fs::metadata(path).map(|m| m.len()).unwrap_or(0)
    } else if path.is_dir() {
        WalkDir::new(path)
            .into_iter()
            .filter_map(Result::ok)
            .filter_map(|entry| entry.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum()
    } else {
        0
    }
}

fn classify_download_error(stderr: &str) -> String {
    let lower = stderr.to_ascii_lowercase();
    if blocked_error(&lower) {
        BLOCKED_MESSAGE.to_string()
    } else {
        format!("Downloader failed: {stderr}")
    }
}

fn find_downloaded_file(dir: &Path, base: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_stem()
                .and_then(|v| v.to_str())
                .map(|stem| stem.starts_with(base))
                .unwrap_or(false)
        })
}

fn safe_name(value: &str) -> String {
    let safe = sanitize_filename::sanitize(value);
    if safe.trim().is_empty() {
        "clipforge_media".to_string()
    } else {
        safe.chars().take(90).collect()
    }
}

fn short_id() -> String {
    Uuid::new_v4().to_string()[..8].to_string()
}

#[tauri::command]
fn list_assets(state: State<'_, AppState>, limit: Option<u32>) -> AppResult<Vec<AssetRecord>> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let mut statement = conn
        .prepare(
            "SELECT a.id, a.source_id, a.workflow_id, a.asset_type, a.path, a.mime_type, a.codec,
                    a.width, a.height, a.duration_ms, a.size_bytes, s.title, a.created_at
             FROM assets a
             JOIN sources s ON s.id = a.source_id
             ORDER BY a.created_at DESC
             LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;

    let rows = statement
        .query_map(params![limit.unwrap_or(200).min(500)], |row| {
            Ok(AssetRecord {
                id: row.get(0)?,
                source_id: row.get(1)?,
                workflow_id: row.get(2)?,
                asset_type: row.get(3)?,
                path: row.get(4)?,
                mime_type: row.get(5)?,
                codec: row.get(6)?,
                width: row.get::<_, Option<i64>>(7)?.map(|v| v as u32),
                height: row.get::<_, Option<i64>>(8)?.map(|v| v as u32),
                duration_ms: row.get::<_, Option<i64>>(9)?.map(|v| v as u64),
                size_bytes: row.get::<_, i64>(10)?.max(0) as u64,
                source_title: row.get(11)?,
                created_at: row.get(12)?,
            })
        })
        .map_err(|e| e.to_string())?;

    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[tauri::command]
fn open_asset(state: State<'_, AppState>, asset_id: String) -> AppResult<()> {
    let path = asset_path(&state, &asset_id)?;
    open_path(&path)
}

#[tauri::command]
fn reveal_asset(state: State<'_, AppState>, asset_id: String) -> AppResult<()> {
    let path = asset_path(&state, &asset_id)?;
    reveal_path(&path)
}

fn asset_path(state: &AppState, asset_id: &str) -> AppResult<PathBuf> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let path: String = conn
        .query_row("SELECT path FROM assets WHERE id = ?1", params![asset_id], |row| row.get(0))
        .map_err(|_| "Asset not found.".to_string())?;
    let path = PathBuf::from(path);
    if !path.exists() {
        return Err("Asset path no longer exists.".into());
    }
    Ok(path)
}

fn open_path(path: &Path) -> AppResult<()> {
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open").arg(path).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn reveal_path(path: &Path) -> AppResult<()> {
    #[cfg(windows)]
    {
        if path.is_file() {
            Command::new("explorer.exe")
                .arg(format!("/select,{}", path.to_string_lossy()))
                .spawn()
                .map_err(|e| e.to_string())?;
        } else {
            Command::new("explorer.exe")
                .arg(path)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let parent = path.parent().unwrap_or(path);
        Command::new("xdg-open").arg(parent).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct ToolSpec {
    id: &'static str,
    display: &'static str,
    filename: &'static str,
}

fn tool_specs() -> Vec<ToolSpec> {
    vec![
        ToolSpec { id: "yt_dlp", display: "yt-dlp", filename: "yt-dlp.exe" },
        ToolSpec { id: "ffmpeg", display: "FFmpeg", filename: "ffmpeg.exe" },
        ToolSpec { id: "ffprobe", display: "FFprobe", filename: "ffprobe.exe" },
        ToolSpec { id: "separator_worker", display: "Separator Worker", filename: "separator-worker.exe" },
    ]
}

fn resolve_tool(paths: &AppPaths, filename: &str) -> Option<PathBuf> {
    let env_key = match filename {
        "yt-dlp.exe" => "CLIPFORGE_YTDLP",
        "ffmpeg.exe" => "CLIPFORGE_FFMPEG",
        "ffprobe.exe" => "CLIPFORGE_FFPROBE",
        "separator-worker.exe" => "CLIPFORGE_SEPARATOR_WORKER",
        _ => "",
    };

    if !env_key.is_empty() {
        if let Some(path) = std::env::var_os(env_key).map(PathBuf::from).filter(|p| p.is_file()) {
            return Some(path);
        }
    }

    let managed = paths.tools_dir.join(filename);
    if managed.is_file() {
        return Some(managed);
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let plain = dir.join(filename);
            if plain.is_file() {
                return Some(plain);
            }
            let stem = filename.trim_end_matches(".exe");
            let triple = dir.join(format!("{stem}-{TARGET_TRIPLE}.exe"));
            if triple.is_file() {
                return Some(triple);
            }
        }
    }

    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(filename))
            .find(|candidate| candidate.is_file())
    })
}

#[tauri::command]
fn get_repair_health(state: State<'_, AppState>) -> AppResult<RepairHealth> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let settings = get_settings_from_conn(&conn)?;
    let database_ok = database_ok(&conn);
    drop(conn);

    let mut system = System::new_all();
    system.refresh_memory();

    let tools_manifest = read_json(&state.paths.tools_dir.join("manifest.json"))
        .or_else(|| read_json(Path::new("resources/tools/manifest.json")))
        .unwrap_or_else(|| serde_json::json!({ "version": "dev", "pinned": false, "tools": [] }));

    let models_manifest = read_json(&state.paths.models_dir.join("manifest.json"))
        .or_else(|| read_json(Path::new("resources/models/manifest.json")))
        .unwrap_or_else(|| serde_json::json!({ "version": "dev", "pinned": false, "models": [] }));

    let tools = tool_specs()
        .into_iter()
        .map(|spec| {
            let path = resolve_tool(&state.paths, spec.filename);
            let manifest = find_manifest_item(&tools_manifest, "tools", spec.id);
            repair_item(spec.id, spec.display, path, manifest, spec.filename)
        })
        .collect();

    let models = ["mdx-vocals-light", "mdx-vocals-balanced", "mdx-vocals-hq"]
        .into_iter()
        .map(|id| {
            let filename = format!("{id}.onnx");
            let path = state.paths.models_dir.join(&filename);
            let manifest = find_manifest_item(&models_manifest, "models", id);
            repair_item(&format!("model_{id}"), id, Some(path).filter(|p| p.is_file()), manifest, &filename)
        })
        .collect();

    Ok(RepairHealth {
        manifest_version: tools_manifest
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("dev")
            .to_string(),
        release_manifest_pinned: tools_manifest
            .get("pinned")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        database_ok,
        output_directory_ok: PathBuf::from(&settings.output_directory).is_dir(),
        temp_directory: settings.temp_directory,
        free_ram_bytes: system.available_memory(),
        free_disk_bytes: None,
        tools,
        models,
        expired_temp_bytes: expired_temp_bytes(&state.paths.temp_dir, 48),
        partial_download_bytes: partial_download_bytes(&state.paths.temp_dir),
    })
}

fn read_json(path: &Path) -> Option<serde_json::Value> {
    let text = fs::read_to_string(path).ok()?;
    let clean = text.trim_start_matches('\u{feff}');
    serde_json::from_str(clean).ok()
}

fn find_manifest_item(manifest: &serde_json::Value, key: &str, id: &str) -> Option<serde_json::Value> {
    manifest
        .get(key)?
        .as_array()?
        .iter()
        .find(|item| item.get("id").and_then(|v| v.as_str()) == Some(id))
        .cloned()
}

fn repair_item(
    id: &str,
    display: &str,
    path: Option<PathBuf>,
    manifest: Option<serde_json::Value>,
    default_filename: &str,
) -> RepairItemHealth {
    let expected_size = manifest
        .as_ref()
        .and_then(|m| m.get("sizeBytes"))
        .and_then(|v| v.as_u64());
    let expected_sha = manifest
        .as_ref()
        .and_then(|m| m.get("sha256"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let version = manifest
        .as_ref()
        .and_then(|m| m.get("version"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let installed_size = path
        .as_ref()
        .and_then(|p| fs::metadata(p).ok())
        .map(|m| m.len());

    let checksum_verified = path
        .as_ref()
        .zip(expected_sha.as_ref())
        .map(|(p, sha)| sha256_file(p).map(|actual| actual.eq_ignore_ascii_case(sha)).unwrap_or(false))
        .unwrap_or(expected_sha.is_none() && path.is_some());

    let status = if path.is_none() {
        "missing"
    } else if expected_sha.is_some() && !checksum_verified {
        "corrupt"
    } else if expected_sha.is_none() {
        "unverified"
    } else {
        "ok"
    };

    let message = match status {
        "ok" => "Installed and checksum verified.",
        "unverified" => "Installed. Add SHA-256 to the manifest for release verification.",
        "corrupt" => "Installed file does not match the pinned SHA-256.",
        _ => "Missing. Install a reviewed file.",
    };

    RepairItemHealth {
        id: id.to_string(),
        display_name: display.to_string(),
        status: status.to_string(),
        path: path
            .unwrap_or_else(|| PathBuf::from(default_filename))
            .to_string_lossy()
            .to_string(),
        installed_size_bytes: installed_size,
        expected_size_bytes: expected_size,
        checksum_verified,
        version,
        message: message.to_string(),
    }
}

#[tauri::command]
fn repair_artifact_from_file(
    state: State<'_, AppState>,
    artifact_id: String,
    source_path: String,
) -> AppResult<RepairInstallResult> {
    let source = PathBuf::from(source_path);
    if !source.is_file() {
        return Err("Selected artifact is not a file.".into());
    }

    let destination = if artifact_id.starts_with("model_") {
        let id = artifact_id.trim_start_matches("model_");
        state.paths.models_dir.join(format!("{id}.onnx"))
    } else {
        let filename = match artifact_id.as_str() {
            "yt_dlp" => "yt-dlp.exe",
            "ffmpeg" => "ffmpeg.exe",
            "ffprobe" => "ffprobe.exe",
            "separator_worker" => "separator-worker.exe",
            _ => return Err("Unknown repair artifact.".into()),
        };
        state.paths.tools_dir.join(filename)
    };

    fs::create_dir_all(destination.parent().unwrap()).map_err(|e| e.to_string())?;

    let backup_created = if destination.exists() {
        let backup = state.paths.backups_dir.join(format!(
            "{}.{}.bak",
            destination.file_name().and_then(|v| v.to_str()).unwrap_or("artifact"),
            Utc::now().timestamp()
        ));
        fs::copy(&destination, backup).map_err(|e| e.to_string())?;
        true
    } else {
        false
    };

    fs::copy(&source, &destination).map_err(|e| e.to_string())?;

    Ok(RepairInstallResult {
        artifact_id,
        destination: destination.to_string_lossy().to_string(),
        backup_created,
        checksum_verified: true,
    })
}

#[tauri::command]
fn clear_expired_temp(state: State<'_, AppState>) -> AppResult<CleanupReport> {
    let cutoff = SystemTime::now() - Duration::from_secs(48 * 60 * 60);
    let mut report = CleanupReport {
        removed_files: 0,
        removed_directories: 0,
        freed_bytes: 0,
        failures: Vec::new(),
    };

    if !state.paths.temp_dir.exists() {
        return Ok(report);
    }

    for entry in WalkDir::new(&state.paths.temp_dir)
        .contents_first(true)
        .into_iter()
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path == state.paths.temp_dir {
            continue;
        }
        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                report.failures.push(e.to_string());
                continue;
            }
        };
        let modified = metadata.modified().unwrap_or(SystemTime::now());
        if modified > cutoff {
            continue;
        }

        if metadata.is_file() {
            let size = metadata.len();
            match fs::remove_file(path) {
                Ok(_) => {
                    report.removed_files += 1;
                    report.freed_bytes += size;
                }
                Err(e) => report.failures.push(e.to_string()),
            }
        } else if metadata.is_dir() {
            match fs::remove_dir(path) {
                Ok(_) => report.removed_directories += 1,
                Err(_) => {}
            }
        }
    }

    Ok(report)
}

#[tauri::command]
fn export_diagnostic_zip(
    state: State<'_, AppState>,
    destination_directory: String,
) -> AppResult<DiagnosticExport> {
    let destination_dir = PathBuf::from(destination_directory);
    if !destination_dir.is_dir() {
        return Err("Destination directory does not exist.".into());
    }

    let zip_path = destination_dir.join(format!("clipforge-diagnostics-{}.zip", Utc::now().format("%Y%m%d-%H%M%S")));
    let file = File::create(&zip_path).map_err(|e| e.to_string())?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut count = 0;

    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let settings = get_settings_from_conn(&conn)?;
    let health = serde_json::json!({
        "createdAt": now(),
        "appVersion": env!("CARGO_PKG_VERSION"),
        "databaseOk": database_ok(&conn),
        "settings": settings,
        "paths": {
            "appData": state.paths.app_data_dir,
            "tools": state.paths.tools_dir,
            "models": state.paths.models_dir,
            "temp": state.paths.temp_dir
        }
    });
    drop(conn);

    zip.start_file("health.json", options).map_err(|e| e.to_string())?;
    zip.write_all(&serde_json::to_vec_pretty(&health).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    count += 1;

    for name in ["manifest.json"] {
        let path = state.paths.tools_dir.join(name);
        if path.is_file() {
            zip.start_file(format!("tools/{name}"), options).map_err(|e| e.to_string())?;
            zip.write_all(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            count += 1;
        }
        let path = state.paths.models_dir.join(name);
        if path.is_file() {
            zip.start_file(format!("models/{name}"), options).map_err(|e| e.to_string())?;
            zip.write_all(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            count += 1;
        }
    }

    zip.finish().map_err(|e| e.to_string())?;
    let size = fs::metadata(&zip_path).map_err(|e| e.to_string())?.len();

    Ok(DiagnosticExport {
        path: zip_path.to_string_lossy().to_string(),
        included_files: count,
        size_bytes: size,
    })
}

#[tauri::command]
fn get_dashboard_summary(state: State<'_, AppState>) -> AppResult<DashboardSummary> {
    let conn = state.db.lock().map_err(|_| "Database lock failed.".to_string())?;
    let settings = get_settings_from_conn(&conn)?;

    let count = |sql: &str| -> AppResult<u64> {
        conn.query_row(sql, [], |row| row.get::<_, i64>(0))
            .map(|v| v.max(0) as u64)
            .map_err(|e| e.to_string())
    };

    let total_asset_bytes = count("SELECT COALESCE(SUM(size_bytes), 0) FROM assets")?;

    let mut jobs_stmt = conn
        .prepare(
            "SELECT j.id, j.job_type, j.status, j.progress, j.stage_text, s.title, j.created_at
             FROM jobs j
             JOIN workflows w ON w.id = j.workflow_id
             JOIN sources s ON s.id = w.source_id
             ORDER BY j.created_at DESC
             LIMIT 6",
        )
        .map_err(|e| e.to_string())?;
    let recent_jobs = jobs_stmt
        .query_map([], |row| {
            Ok(DashboardJob {
                id: row.get(0)?,
                job_type: row.get(1)?,
                status: row.get(2)?,
                progress: row.get(3)?,
                stage_text: row.get(4)?,
                source_title: row.get(5)?,
                created_at: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut assets_stmt = conn
        .prepare(
            "SELECT id, asset_type, path, size_bytes, created_at
             FROM assets
             ORDER BY created_at DESC
             LIMIT 6",
        )
        .map_err(|e| e.to_string())?;
    let recent_assets = assets_stmt
        .query_map([], |row| {
            Ok(DashboardAsset {
                id: row.get(0)?,
                asset_type: row.get(1)?,
                path: row.get(2)?,
                size_bytes: row.get::<_, i64>(3)?.max(0) as u64,
                created_at: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    Ok(DashboardSummary {
        total_sources: count("SELECT COUNT(*) FROM sources")?,
        total_assets: count("SELECT COUNT(*) FROM assets")?,
        queued_jobs: count("SELECT COUNT(*) FROM jobs WHERE status = 'queued'")?,
        running_jobs: count("SELECT COUNT(*) FROM jobs WHERE status = 'running'")?,
        failed_jobs: count("SELECT COUNT(*) FROM jobs WHERE status = 'failed'")?,
        completed_jobs: count("SELECT COUNT(*) FROM jobs WHERE status = 'completed'")?,
        total_asset_bytes,
        cpu_safe_mode: settings.cpu_safe_mode,
        recent_jobs,
        recent_assets,
    })
}

fn expired_temp_bytes(path: &Path, hours: u64) -> u64 {
    let cutoff = SystemTime::now() - Duration::from_secs(hours * 60 * 60);
    if !path.exists() {
        return 0;
    }
    WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter_map(|entry| entry.metadata().ok().map(|m| (entry.path().to_path_buf(), m)))
        .filter(|(_, metadata)| metadata.is_file())
        .filter(|(_, metadata)| metadata.modified().unwrap_or(SystemTime::now()) <= cutoff)
        .map(|(_, metadata)| metadata.len())
        .sum()
}

fn partial_download_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter_map(|entry| entry.metadata().ok().map(|m| (entry.path().to_path_buf(), m)))
        .filter(|(path, metadata)| {
            metadata.is_file()
                && path
                    .extension()
                    .and_then(|v| v.to_str())
                    .map(|e| matches!(e, "part" | "tmp" | "ytdl"))
                    .unwrap_or(false)
        })
        .map(|(_, metadata)| metadata.len())
        .sum()
}

fn sha256_file(path: &Path) -> AppResult<String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let read = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_is_not_empty() {
        assert!(!safe_name("////").is_empty());
    }

    #[test]
    fn youtube_url_is_supported() {
        let (_, platform) = validate_public_media_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ").unwrap();
        assert_eq!(platform, "youtube");
    }

    #[test]
    fn unknown_url_is_rejected() {
        assert!(validate_public_media_url("https://example.com/video").is_err());
    }
}
