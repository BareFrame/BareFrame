use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::Write;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use crate::util::{hidden_cmd, round1};

const REPO_OWNER: &str = "BareFrame";
const REPO_NAME: &str = "BareFrame";

pub fn parse_semver(v: &str) -> [u32; 3] {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let core = clean.split('-').next().unwrap_or("0.0.0");
    let mut parts = core.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    [
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    ]
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let a = parse_semver(latest);
    let b = parse_semver(current);
    for i in 0..3 {
        if a[i] > b[i] {
            return true;
        }
        if a[i] < b[i] {
            return false;
        }
    }
    false
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    if bytes < 1024 * 1024 {
        format!("{} KB", (bytes / 1024).max(1))
    } else {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    }
}

pub fn detect_is_portable() -> bool {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            // NSIS installer places uninstall.exe right next to BareFrame.exe
            if dir.join("uninstall.exe").exists() {
                return false;
            }
        }
        let name = exe
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if name.contains("portable") {
            return true;
        }
    }
    false
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: Option<String>,
    html_url: Option<String>,
    body: Option<String>,
    assets: Option<Vec<GhAsset>>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResponse {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: String,
    pub is_portable: bool,
    pub update_type: String,
    pub release_url: String,
    pub download_url: Option<String>,
    pub asset_name: String,
    pub size_bytes: u64,
    #[serde(rename = "sizeMB")]
    pub size_mb: f64,
    pub size_display: String,
    pub notes: String,
}

pub async fn check_for_update(current_version: &str) -> Result<UpdateCheckResponse, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("BareFrame/{}", current_version))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!(
        "https://api.github.com/repos/{}/{}/releases/latest",
        REPO_OWNER, REPO_NAME
    );
    let rel: GhRelease = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let latest_tag = rel.tag_name.unwrap_or_default();
    let latest_version = latest_tag.trim_start_matches(['v', 'V']).to_string();
    let has_update = is_newer_version(&latest_version, current_version);

    let is_portable = detect_is_portable();
    let preferred_name = if is_portable {
        "BareFrame-Portable.exe"
    } else {
        "BareFrame-Setup.exe"
    };

    let assets = rel.assets.unwrap_or_default();
    let chosen = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(preferred_name))
        .or_else(|| assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".exe")));

    let size_bytes = chosen.map(|a| a.size).unwrap_or(0);
    let notes = rel
        .body
        .unwrap_or_default()
        .trim()
        .chars()
        .take(600)
        .collect::<String>();

    Ok(UpdateCheckResponse {
        has_update,
        current_version: current_version.to_string(),
        latest_version,
        is_portable,
        update_type: "full".into(), // Native Rust binary is already tiny (~3-5 MB total!)
        release_url: rel.html_url.unwrap_or_else(|| {
            format!("https://github.com/{}/{}/releases/latest", REPO_OWNER, REPO_NAME)
        }),
        download_url: chosen.map(|a| a.browser_download_url.clone()),
        asset_name: chosen
            .map(|a| a.name.clone())
            .unwrap_or_else(|| preferred_name.to_string()),
        size_bytes,
        size_mb: round1(size_bytes as f64 / 1_048_576.0),
        size_display: format_bytes(size_bytes),
        notes,
    })
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateInput {
    pub download_url: Option<String>,
    pub latest_version: Option<String>,
    pub is_portable: Option<bool>,
    pub size_bytes: Option<u64>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload {
    pct: u64,
    received_bytes: u64,
    total_bytes: u64,
    #[serde(rename = "receivedMB")]
    received_mb: f64,
    #[serde(rename = "totalMB")]
    total_mb: f64,
    received_display: String,
    total_display: String,
    #[serde(rename = "speedMBps")]
    speed_mbps: f64,
    status: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateResponse {
    pub launched: bool,
    pub exe_path: String,
}

pub async fn install_update(
    app: AppHandle,
    current_version: &str,
    info: InstallUpdateInput,
) -> Result<InstallUpdateResponse, String> {
    let url = info.download_url.unwrap_or_default();
    if !url.to_ascii_lowercase().starts_with("https://github.com/bareframe/bareframe/") {
        return Err("Invalid update download URL".into());
    }

    let is_portable = info.is_portable.unwrap_or_else(detect_is_portable);
    let safe_ver: String = info
        .latest_version
        .unwrap_or_else(|| "latest".into())
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
        .collect();
    let file_name = if is_portable {
        format!("BareFrame-Portable-{}.exe", safe_ver)
    } else {
        format!("BareFrame-Setup-{}.exe", safe_ver)
    };
    let dest_path = env::temp_dir().join(&file_name);

    let client = reqwest::Client::builder()
        .user_agent(format!("BareFrame/{}", current_version))
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    let total_bytes = resp
        .content_length()
        .filter(|&n| n > 0)
        .or(info.size_bytes)
        .unwrap_or(0);

    let mut file = fs::File::create(&dest_path).map_err(|e| e.to_string())?;
    let mut stream = resp.bytes_stream();
    let mut received: u64 = 0;
    let started = Instant::now();
    let mut last_emit = Instant::now();

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| e.to_string())?;
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        received += chunk.len() as u64;

        if last_emit.elapsed().as_millis() >= 80 || (total_bytes > 0 && received >= total_bytes) {
            last_emit = Instant::now();
            let elapsed_sec = started.elapsed().as_secs_f64().max(0.15);
            let speed_mbps = round1((received as f64 / 1_048_576.0) / elapsed_sec);
            let pct = if total_bytes > 0 {
                ((received as f64 / total_bytes as f64) * 100.0).round().min(100.0) as u64
            } else {
                0
            };
            let _ = app.emit(
                "updater:progress",
                ProgressPayload {
                    pct,
                    received_bytes: received,
                    total_bytes,
                    received_mb: round1(received as f64 / 1_048_576.0),
                    total_mb: round1(total_bytes as f64 / 1_048_576.0),
                    received_display: format_bytes(received),
                    total_display: format_bytes(total_bytes),
                    speed_mbps,
                    status: "Downloading…".into(),
                },
            );
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    // Reject truncated error responses (< 1 MB; Native Rust installer is ~2.5-10 MB)
    if received < 1_048_576 {
        let _ = fs::remove_file(&dest_path);
        return Err("Downloaded update file was incomplete or corrupted.".into());
    }

    let _ = app.emit(
        "updater:progress",
        ProgressPayload {
            pct: 100,
            received_bytes: received,
            total_bytes: received,
            received_mb: round1(received as f64 / 1_048_576.0),
            total_mb: round1(received as f64 / 1_048_576.0),
            received_display: format_bytes(received),
            total_display: format_bytes(received),
            speed_mbps: 0.0,
            status: "Installing & restarting BareFrame…".into(),
        },
    );

    let current_exe = env::current_exe().map_err(|e| e.to_string())?;
    let exe_name = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("BareFrame.exe");
    let current_str = current_exe.to_string_lossy().to_string();
    let dl_str = dest_path.to_string_lossy().to_string();
    let bat_path = env::temp_dir().join(format!(
        "bareframe-update-{}.cmd",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));

    let install_dir = current_exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let d_arg = if !install_dir.is_empty() {
        format!(" /D={}", install_dir)
    } else {
        String::new()
    };

    let bat_content = if is_portable {
        format!(
            "@echo off\r\n\
             ping 127.0.0.1 -n 3 >nul\r\n\
             taskkill /F /IM \"{exe_name}\" >nul 2>&1\r\n\
             ping 127.0.0.1 -n 2 >nul\r\n\
             copy /Y \"{dl_str}\" \"{current_str}\" >nul 2>&1\r\n\
             if errorlevel 1 (\r\n\
               ping 127.0.0.1 -n 3 >nul\r\n\
               copy /Y \"{dl_str}\" \"{current_str}\" >nul 2>&1\r\n\
             )\r\n\
             if exist \"{current_str}\" (\r\n\
               del /f /q \"{dl_str}\" >nul 2>&1\r\n\
               start \"\" \"{current_str}\"\r\n\
             ) else (\r\n\
               start \"\" \"{dl_str}\"\r\n\
             )\r\n\
             del /f /q \"%~f0\" >nul 2>&1\r\n"
        )
    } else {
        format!(
            "@echo off\r\n\
             ping 127.0.0.1 -n 3 >nul\r\n\
             taskkill /F /IM \"{exe_name}\" >nul 2>&1\r\n\
             ping 127.0.0.1 -n 2 >nul\r\n\
             start \"\" /wait \"{dl_str}\" /S{d_arg}\r\n\
             if errorlevel 1 (\r\n\
               ping 127.0.0.1 -n 3 >nul\r\n\
               start \"\" /wait \"{dl_str}\" /S{d_arg}\r\n\
             )\r\n\
             ping 127.0.0.1 -n 2 >nul\r\n\
             del /f /q \"{dl_str}\" >nul 2>&1\r\n\
             if exist \"{current_str}\" (\r\n\
               start \"\" \"{current_str}\"\r\n\
             ) else if exist \"%LOCALAPPDATA%\\BareFrame\\BareFrame.exe\" (\r\n\
               start \"\" \"%LOCALAPPDATA%\\BareFrame\\BareFrame.exe\"\r\n\
             ) else if exist \"%LOCALAPPDATA%\\Programs\\BareFrame\\BareFrame.exe\" (\r\n\
               start \"\" \"%LOCALAPPDATA%\\Programs\\BareFrame\\BareFrame.exe\"\r\n\
             )\r\n\
             del /f /q \"%~f0\" >nul 2>&1\r\n"
        )
    };

    fs::write(&bat_path, bat_content).map_err(|e| e.to_string())?;
    let bat_str = bat_path.to_string_lossy().to_string();
    let _ = hidden_cmd("cmd.exe").args(["/c", &bat_str]).spawn();

    let app_exit = app.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        app_exit.exit(0);
    });

    Ok(InstallUpdateResponse {
        launched: true,
        exe_path: dl_str,
    })
}
