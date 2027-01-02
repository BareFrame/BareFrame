use libloading::{Library, Symbol};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use sysinfo::{ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter};
use crate::games::get_game_profile;
use crate::util::{is_elevated, round1, round2};

static TIMER_ACTIVE: AtomicBool = AtomicBool::new(false);
static WATCHER_ACTIVE: AtomicBool = AtomicBool::new(false);
static WATCHER_THREAD_RUNNING: AtomicBool = AtomicBool::new(false);
static AUTO_CLOSE_HOGS: AtomicBool = AtomicBool::new(false);
static AUTO_STANDBY_GUARD: AtomicBool = AtomicBool::new(true);
static WATCHED_GAME_ID: Mutex<Option<String>> = Mutex::new(None);

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct GameModePrefs {
    timer_active: bool,
    watcher_active: bool,
    auto_close_hogs: bool,
    auto_standby_guard: bool,
    watched_game_id: String,
}

fn prefs_path() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    Some(PathBuf::from(appdata).join("BareFrame").join("gamemode_prefs.json"))
}

fn save_prefs() {
    let Some(path) = prefs_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let watched_game_id = WATCHED_GAME_ID
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| "valorant".into());
    let prefs = GameModePrefs {
        timer_active: TIMER_ACTIVE.load(Ordering::SeqCst),
        watcher_active: WATCHER_ACTIVE.load(Ordering::SeqCst),
        auto_close_hogs: AUTO_CLOSE_HOGS.load(Ordering::SeqCst),
        auto_standby_guard: AUTO_STANDBY_GUARD.load(Ordering::SeqCst),
        watched_game_id,
    };
    if let Ok(json) = serde_json::to_string_pretty(&prefs) {
        let _ = std::fs::write(path, json);
    }
}

pub fn restore_saved_state(app: AppHandle) {
    let Some(path) = prefs_path() else { return };
    let Ok(raw) = std::fs::read_to_string(path) else { return };
    let Ok(prefs) = serde_json::from_str::<GameModePrefs>(&raw) else { return };

    AUTO_CLOSE_HOGS.store(prefs.auto_close_hogs, Ordering::SeqCst);
    AUTO_STANDBY_GUARD.store(prefs.auto_standby_guard, Ordering::SeqCst);
    if let Ok(mut guard) = WATCHED_GAME_ID.lock() {
        *guard = Some(prefs.watched_game_id.clone());
    }
    if prefs.timer_active {
        let _ = set_precision_timer_internal(true, false);
    }
    if prefs.watcher_active {
        let _ = set_auto_watcher_internal(app, true, &prefs.watched_game_id, false);
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TimerStatusResponse {
    pub active: bool,
    pub current_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub watcher_active: bool,
    pub auto_close_hogs: bool,
    pub auto_standby_guard: bool,
    pub watched_game_id: String,
    pub detail: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameModeEvent {
    pub kind: String,
    pub game_name: String,
    pub message: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OverlayContender {
    pub process_name: String,
    pub label: String,
    pub risk: String,
    pub ram_mb: f64,
    pub count: usize,
    pub tip: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OverlayScanResponse {
    pub total_mb: f64,
    pub high_risk_count: usize,
    pub contenders: Vec<OverlayContender>,
}

fn query_timer_ms() -> (f64, f64, f64) {
    type NtQueryTimerResolutionFn = unsafe extern "system" fn(*mut u32, *mut u32, *mut u32) -> i32;
    unsafe {
        if let Ok(ntdll) = Library::new("ntdll.dll") {
            if let Ok(func) = ntdll.get::<NtQueryTimerResolutionFn>(b"NtQueryTimerResolution\0") {
                let mut min_res: u32 = 156_250;
                let mut max_res: u32 = 5_000;
                let mut cur_res: u32 = 156_250;
                if func(&mut min_res, &mut max_res, &mut cur_res) == 0 {
                    return (
                        round2(cur_res as f64 / 10_000.0),
                        round2(max_res as f64 / 10_000.0),
                        round2(min_res as f64 / 10_000.0),
                    );
                }
            }
        }
    }
    (15.63, 0.50, 15.63)
}

pub fn set_precision_timer(enable: bool) -> Result<TimerStatusResponse, String> {
    set_precision_timer_internal(enable, true)
}

fn set_precision_timer_internal(enable: bool, persist: bool) -> Result<TimerStatusResponse, String> {
    type NtSetTimerResolutionFn = unsafe extern "system" fn(u32, u8, *mut u32) -> i32;
    let desired_100ns: u32 = 5_000; // 0.50 ms

    unsafe {
        let ntdll = Library::new("ntdll.dll").map_err(|e| e.to_string())?;
        let func: Symbol<NtSetTimerResolutionFn> = ntdll
            .get(b"NtSetTimerResolution\0")
            .map_err(|e| e.to_string())?;
        let mut actual: u32 = 0;
        let status = func(desired_100ns, if enable { 1 } else { 0 }, &mut actual);
        if status < 0 {
            return Err(format!("NtSetTimerResolution returned 0x{:08X}", status as u32));
        }
    }

    TIMER_ACTIVE.store(enable, Ordering::SeqCst);
    if persist {
        save_prefs();
    }
    Ok(get_gamemode_status())
}

pub fn get_gamemode_status() -> TimerStatusResponse {
    let (cur_ms, min_ms, max_ms) = query_timer_ms();
    let active = TIMER_ACTIVE.load(Ordering::SeqCst);
    let watcher_active = WATCHER_ACTIVE.load(Ordering::SeqCst);
    let watched_game_id = WATCHED_GAME_ID
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| "valorant".into());

    let detail = if active {
        format!("0.5 ms precision timer active (current OS tick: {:.2} ms).", cur_ms)
    } else {
        format!("Standard Windows timer tick ({:.2} ms).", cur_ms)
    };

    TimerStatusResponse {
        active,
        current_ms: cur_ms,
        min_ms,
        max_ms,
        watcher_active,
        auto_close_hogs: AUTO_CLOSE_HOGS.load(Ordering::SeqCst),
        auto_standby_guard: AUTO_STANDBY_GUARD.load(Ordering::SeqCst),
        watched_game_id,
        detail,
    }
}

/// Safely boosts a running game process to HIGH_PRIORITY_CLASS (never REALTIME, so USB/audio stay responsive).
fn boost_process_priority_high(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, SetPriorityClass, HIGH_PRIORITY_CLASS, PROCESS_SET_INFORMATION,
    };
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let ok = SetPriorityClass(h, HIGH_PRIORITY_CLASS) != 0;
        CloseHandle(h);
        ok
    }
}

pub fn set_session_options(auto_close_hogs: Option<bool>, auto_standby_guard: Option<bool>) -> TimerStatusResponse {
    if let Some(v) = auto_close_hogs {
        AUTO_CLOSE_HOGS.store(v, Ordering::SeqCst);
    }
    if let Some(v) = auto_standby_guard {
        AUTO_STANDBY_GUARD.store(v, Ordering::SeqCst);
    }
    save_prefs();
    get_gamemode_status()
}

pub fn set_auto_watcher(app: AppHandle, enable: bool, game_id: &str) -> TimerStatusResponse {
    set_auto_watcher_internal(app, enable, game_id, true)
}

fn set_auto_watcher_internal(app: AppHandle, enable: bool, game_id: &str, persist: bool) -> TimerStatusResponse {
    if let Ok(mut guard) = WATCHED_GAME_ID.lock() {
        *guard = Some(game_id.to_string());
    }
    WATCHER_ACTIVE.store(enable, Ordering::SeqCst);
    if persist {
        save_prefs();
    }

    if enable && !WATCHER_THREAD_RUNNING.swap(true, Ordering::SeqCst) {
        std::thread::spawn(move || {
            let mut game_was_running = false;
            let mut timer_auto_enabled = false;
            let mut last_standby_purge = std::time::Instant::now() - Duration::from_secs(120);
            let mut sys = System::new();

            while WATCHER_ACTIVE.load(Ordering::SeqCst) {
                let gid = WATCHED_GAME_ID
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .unwrap_or_else(|| "valorant".into());
                let profile = get_game_profile(&gid);
                let targets: Vec<String> = profile
                    .executables
                    .iter()
                    .map(|e| e.to_ascii_lowercase())
                    .collect();

                sys.refresh_processes(ProcessesToUpdate::All, false);
                let mut matched_pids: Vec<u32> = Vec::new();
                for (pid, p) in sys.processes() {
                    let n = p.name().to_string_lossy().to_ascii_lowercase();
                    if targets.iter().any(|t| n == *t) {
                        matched_pids.push(pid.as_u32());
                    }
                }
                let running_now = !matched_pids.is_empty();

                if running_now && !game_was_running {
                    game_was_running = true;
                    let mut notes = Vec::new();
                    if !TIMER_ACTIVE.load(Ordering::SeqCst) && set_precision_timer(true).is_ok() {
                        timer_auto_enabled = true;
                        notes.push("0.5 ms timer".to_string());
                    }
                    let boosted_any = matched_pids.iter().any(|&pid| boost_process_priority_high(pid));
                    if boosted_any {
                        notes.push("High CPU priority".to_string());
                    }
                    if AUTO_CLOSE_HOGS.load(Ordering::SeqCst) {
                        let scan = crate::boost::scan_background_hogs(&gid);
                        let safe_names: Vec<String> = scan
                            .hogs
                            .into_iter()
                            .filter(|h| h.default_check && !h.keep_for_game && !h.is_overlay)
                            .map(|h| h.name)
                            .collect();
                        if !safe_names.is_empty() {
                            let res = crate::boost::purge_background_hogs(&safe_names);
                            if res.closed_count > 0 {
                                notes.push(format!("closed {} safe app(s)", res.closed_count));
                            }
                        }
                    }
                    if is_elevated() && AUTO_STANDBY_GUARD.load(Ordering::SeqCst) {
                        let _ = crate::toolkit::run_cleaner(crate::toolkit::CleanRunInput {
                            purge_standby: Some(true),
                            clean_caches: Some(false),
                        });
                        last_standby_purge = std::time::Instant::now();
                        notes.push("Standby RAM purged".to_string());
                    }
                    let msg = if notes.is_empty() {
                        format!("{} detected — Game Mode active.", profile.short_name)
                    } else {
                        format!("{} launched — {}.", profile.short_name, notes.join(" · "))
                    };
                    let _ = app.emit(
                        "gamemode:event",
                        GameModeEvent {
                            kind: "launched".into(),
                            game_name: profile.short_name.clone(),
                            message: msg,
                        },
                    );
                } else if running_now && game_was_running {
                    // Continuous ISLC-style Standby RAM Guard while gaming (60s cooldown)
                    if is_elevated()
                        && AUTO_STANDBY_GUARD.load(Ordering::SeqCst)
                        && last_standby_purge.elapsed() >= Duration::from_secs(60)
                    {
                        sys.refresh_memory();
                        let total = sys.total_memory();
                        let avail = sys.available_memory();
                        let threshold = (total / 5).min(4 * 1_073_741_824); // < 4 GB or < 20% free
                        if total > 0 && avail < threshold {
                            if let Ok(res) = crate::toolkit::run_cleaner(crate::toolkit::CleanRunInput {
                                purge_standby: Some(true),
                                clean_caches: Some(false),
                            }) {
                                last_standby_purge = std::time::Instant::now();
                                if res.standby_freed_mb >= 128.0 {
                                    let _ = app.emit(
                                        "gamemode:event",
                                        GameModeEvent {
                                            kind: "standby_trimmed".into(),
                                            game_name: profile.short_name.clone(),
                                            message: format!(
                                                "Standby RAM Guard freed {:.0} MB mid-session.",
                                                res.standby_freed_mb
                                            ),
                                        },
                                    );
                                }
                            }
                        }
                    }
                } else if !running_now && game_was_running {
                    game_was_running = false;
                    if timer_auto_enabled {
                        let _ = set_precision_timer(false);
                        timer_auto_enabled = false;
                    }
                    let _ = app.emit(
                        "gamemode:event",
                        GameModeEvent {
                            kind: "exited".into(),
                            game_name: profile.short_name.clone(),
                            message: format!(
                                "{} closed — released 0.5 ms timer back to Windows default.",
                                profile.short_name
                            ),
                        },
                    );
                }

                std::thread::sleep(Duration::from_millis(2500));
            }

            if timer_auto_enabled {
                let _ = set_precision_timer(false);
            }
            WATCHER_THREAD_RUNNING.store(false, Ordering::SeqCst);
        });
    }

    get_gamemode_status()
}

pub fn scan_gpu_contention() -> OverlayScanResponse {
    // Known GPU compositor & overlay contenders
    let rules: [(&str, &str, &str, &str); 13] = [
        ("nvidia overlay.exe", "NVIDIA Overlay / Instant Replay", "HIGH", "Hooks DirectX present queue; turn off Overlay in NVIDIA App -> Settings."),
        ("overwolf.exe", "Overwolf Overlay", "HIGH", "Injects Chromium webviews into DirectX; close before competitive matches."),
        ("overwolfbrowser.exe", "Overwolf Browser", "HIGH", "Hardware-accelerated overlay renderer competing for GPU frames."),
        ("wallpaper64.exe", "Wallpaper Engine (64-bit)", "HIGH", "Renders live GPU shaders on desktop; pause or close while gaming."),
        ("wallpaper32.exe", "Wallpaper Engine (32-bit)", "HIGH", "Renders live GPU shaders on desktop; pause or close while gaming."),
        ("medalencoder.exe", "Medal Background Clipper", "HIGH", "Continuously encodes GPU frames in the background."),
        ("discord.exe", "Discord (Hardware Accel / Overlay)", "MED", "Disable In-Game Overlay & Hardware Acceleration in Discord Settings -> Advanced."),
        ("steamwebhelper.exe", "Steam WebHelper / Overlay", "MED", "Disable GPU accelerated rendering in Steam -> Settings -> Interface."),
        ("chrome.exe", "Google Chrome", "MED", "Chromium GPU process shares DWM compositor; close or pause video tabs."),
        ("msedge.exe", "Microsoft Edge", "MED", "Shares GPU compositor memory; close unused tabs before playing."),
        ("opera.exe", "Opera GX / Opera", "MED", "Active browser tabs & GX effects consume GPU/CPU cycles."),
        ("brave.exe", "Brave Browser", "MED", "Close hardware-accelerated video tabs before launching your game."),
        ("spotify.exe", "Spotify Desktop", "MED", "Disable Hardware Acceleration in Spotify -> Settings -> Compatibility."),
    ];

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, false);

    let mut agg: HashMap<&str, (usize, u64, &str, &str, &str)> = HashMap::new();
    for p in sys.processes().values() {
        let pname = p.name().to_string_lossy().to_ascii_lowercase();
        for &(exe, label, risk, tip) in &rules {
            if pname == exe {
                let entry = agg.entry(exe).or_insert((0, 0, label, risk, tip));
                entry.0 += 1;
                entry.1 += p.memory();
                break;
            }
        }
    }

    let mut contenders: Vec<OverlayContender> = agg
        .into_iter()
        .map(|(exe, (count, bytes, label, risk, tip))| OverlayContender {
            process_name: exe.trim_end_matches(".exe").to_string(),
            label: label.into(),
            risk: risk.into(),
            ram_mb: round1(bytes as f64 / 1_048_576.0),
            count,
            tip: tip.into(),
        })
        .collect();

    contenders.sort_by(|a, b| {
        let ra = if a.risk == "HIGH" { 0 } else { 1 };
        let rb = if b.risk == "HIGH" { 0 } else { 1 };
        ra.cmp(&rb).then_with(|| b.ram_mb.partial_cmp(&a.ram_mb).unwrap_or(std::cmp::Ordering::Equal))
    });

    let total_mb = round1(contenders.iter().map(|c| c.ram_mb).sum());
    let high_risk_count = contenders.iter().filter(|c| c.risk == "HIGH").count();

    OverlayScanResponse {
        total_mb,
        high_risk_count,
        contenders,
    }
}
