use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use sysinfo::{Pid, ProcessesToUpdate, System};
use crate::games::get_game_profile;
use crate::util::{is_elevated, round1, round2, run_cmd, CmdResult};

#[derive(Clone)]
struct HogMeta {
    name: &'static str,
    label: &'static str,
    category: &'static str,
    default_check: bool,
    is_overlay: bool,
    is_child: bool,
    service_name: Option<&'static str>,
}

fn hog_catalog() -> Vec<HogMeta> {
    vec![
        // Browsers
        HogMeta { name: "chrome", label: "Google Chrome", category: "Browser", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "msedge", label: "Microsoft Edge", category: "Browser", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "firefox", label: "Mozilla Firefox", category: "Browser", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "opera", label: "Opera", category: "Browser", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "opera_gx", label: "Opera GX", category: "Browser", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "brave", label: "Brave Browser", category: "Browser", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "vivaldi", label: "Vivaldi", category: "Browser", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Arc", label: "Arc Browser", category: "Browser", default_check: true, is_overlay: false, is_child: false, service_name: None },

        // Game Launchers (RiotClientServices intentionally excluded!)
        HogMeta { name: "Riot Client", label: "Riot Client UI", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "RiotClientUx", label: "Riot Client UI", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "RiotClientUxRender", label: "Riot Client Renderer", category: "Launcher", default_check: true, is_overlay: false, is_child: true, service_name: None },
        HogMeta { name: "EpicGamesLauncher", label: "Epic Games Launcher", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "EpicWebHelper", label: "Epic Web Helper", category: "Launcher", default_check: true, is_overlay: false, is_child: true, service_name: None },
        HogMeta { name: "steam", label: "Steam", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "steamwebhelper", label: "Steam Web Helper", category: "Launcher", default_check: true, is_overlay: false, is_child: true, service_name: None },
        HogMeta { name: "EADesktop", label: "EA App", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "EABackgroundService", label: "EA Background Service", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: Some("EABackgroundService") },
        HogMeta { name: "upc", label: "Ubisoft Connect", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "UbisoftConnect", label: "Ubisoft Connect", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Battle.net", label: "Battle.net", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "GalaxyClient", label: "GOG Galaxy", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "XboxPcApp", label: "Xbox App", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Lunar Client", label: "Lunar Client", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "CurseForge", label: "CurseForge", category: "Launcher", default_check: true, is_overlay: false, is_child: false, service_name: None },

        // Overlays & Clippers
        HogMeta { name: "NVIDIA Overlay", label: "NVIDIA Overlay", category: "Overlay", default_check: false, is_overlay: true, is_child: false, service_name: None },
        HogMeta { name: "PresentMon_x64", label: "NVIDIA PresentMon", category: "Overlay", default_check: false, is_overlay: true, is_child: false, service_name: None },
        HogMeta { name: "Overwolf", label: "Overwolf", category: "Overlay", default_check: false, is_overlay: true, is_child: false, service_name: None },
        HogMeta { name: "Blitz", label: "Blitz.gg", category: "Clipper", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Porofessor", label: "Porofessor", category: "Clipper", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Medal", label: "Medal.tv", category: "Clipper", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "MedalEncoder", label: "Medal Encoder", category: "Clipper", default_check: true, is_overlay: false, is_child: true, service_name: None },
        HogMeta { name: "Outplayed", label: "Outplayed", category: "Clipper", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "obs64", label: "OBS Studio", category: "Clipper", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Streamlabs Desktop", label: "Streamlabs", category: "Clipper", default_check: false, is_overlay: false, is_child: false, service_name: None },

        // Windows & Background Utilities
        HogMeta { name: "WinStore.App", label: "Microsoft Store", category: "Windows App", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Widgets", label: "Windows Widgets", category: "Windows App", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "WidgetService", label: "Windows Widget Service", category: "Windows App", default_check: true, is_overlay: false, is_child: true, service_name: None },
        HogMeta { name: "PhoneExperienceHost", label: "Phone Link", category: "Windows App", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "CrossDeviceService", label: "Cross Device Service", category: "Windows App", default_check: true, is_overlay: false, is_child: true, service_name: None },
        HogMeta { name: "CrossDeviceResume", label: "Cross Device Resume", category: "Windows App", default_check: true, is_overlay: false, is_child: true, service_name: None },
        HogMeta { name: "OneDrive", label: "Microsoft OneDrive", category: "Background", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "SnippingTool", label: "Snipping Tool", category: "Windows App", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "OfficeClickToRun", label: "Microsoft Office Updater", category: "Background", default_check: true, is_overlay: false, is_child: false, service_name: Some("ClickToRunSvc") },
        HogMeta { name: "wallpaper64", label: "Wallpaper Engine", category: "GPU Hog", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "wallpaper32", label: "Wallpaper Engine", category: "GPU Hog", default_check: true, is_overlay: false, is_child: false, service_name: None },

        // Media, Chat & Creative
        HogMeta { name: "Spotify", label: "Spotify", category: "Media", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Teams", label: "Microsoft Teams", category: "Chat", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "ms-teams", label: "Microsoft Teams", category: "Chat", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Slack", label: "Slack", category: "Chat", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Zoom", label: "Zoom", category: "Chat", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Discord", label: "Discord", category: "Voice / Chat", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Telegram", label: "Telegram", category: "Chat", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "WhatsApp", label: "WhatsApp", category: "Chat", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Notion", label: "Notion", category: "App", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "AdobeIPCBroker", label: "Adobe IPC Broker", category: "Background", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "CCXProcess", label: "Adobe Creative Cloud", category: "Background", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Creative Cloud", label: "Adobe Creative Cloud", category: "Background", default_check: true, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "DubbingAI", label: "DubbingAI", category: "Audio App", default_check: true, is_overlay: false, is_child: false, service_name: None },

        // Peripherals & Tools
        HogMeta { name: "lghub", label: "Logitech G HUB", category: "Peripheral", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "lghub_agent", label: "Logitech G HUB Agent", category: "Peripheral", default_check: false, is_overlay: false, is_child: true, service_name: None },
        HogMeta { name: "lghub_updater", label: "Logitech G HUB Updater", category: "Peripheral", default_check: true, is_overlay: false, is_child: false, service_name: Some("LGHUBUpdaterService") },
        HogMeta { name: "Razer Synapse 3", label: "Razer Synapse", category: "Peripheral", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "iCUE", label: "Corsair iCUE", category: "Peripheral", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "ArmouryCrate", label: "ASUS Armoury Crate", category: "Peripheral", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "SteelSeriesGG", label: "SteelSeries GG", category: "Peripheral", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "WindowsTerminal", label: "Windows Terminal", category: "Tool", default_check: false, is_overlay: false, is_child: false, service_name: None },
        HogMeta { name: "Code", label: "VS Code", category: "Tool", default_check: false, is_overlay: false, is_child: false, service_name: None },
    ]
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HogEntry {
    pub name: String,
    pub count: usize,
    pub mb: f64,
    pub cpu_sec: f64,
    pub label: String,
    pub category: String,
    pub is_overlay: bool,
    pub service_name: Option<String>,
    pub needs_admin: bool,
    pub keep_for_game: bool,
    pub default_check: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ScanHogsResponse {
    pub is_admin: bool,
    #[serde(rename = "freeRamGB")]
    pub free_ram_gb: f64,
    #[serde(rename = "totalRamGB")]
    pub total_ram_gb: f64,
    pub hogs: Vec<HogEntry>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PurgeHogsResponse {
    pub is_admin: bool,
    pub closed_count: usize,
    #[serde(rename = "freedMB")]
    pub freed_mb: f64,
    pub still_running: Vec<String>,
    pub needs_admin: bool,
}

fn stem_exe(name: &str) -> &str {
    name.strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".EXE"))
        .unwrap_or(name)
}

fn collect_game_pids(sys: &System) -> HashSet<Pid> {
    let protected = [
        "valorant",
        "valorant-win64-shipping",
        "fortniteclient-win64-shipping",
        "cs2",
        "r5apex",
        "r5apex_dx12",
        "rainbowsix",
        "rainbowsix_dx12",
    ];
    let mut set = HashSet::new();
    for (pid, proc_) in sys.processes() {
        let s = stem_exe(&proc_.name().to_string_lossy()).to_ascii_lowercase();
        if protected.contains(&s.as_str()) {
            set.insert(*pid);
        }
    }
    set
}

fn process_cpu_ms(pid: u32) -> u64 {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return 0;
        }
        let mut c = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let mut e = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let mut k = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let mut u = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
        CloseHandle(h);
        if ok == 0 {
            return 0;
        }
        let kt = ((k.dwHighDateTime as u64) << 32) | (k.dwLowDateTime as u64);
        let ut = ((u.dwHighDateTime as u64) << 32) | (u.dwLowDateTime as u64);
        (kt + ut) / 10_000
    }
}

fn is_game_owned_epic_helper(sys: &System, proc_: &sysinfo::Process, game_pids: &HashSet<Pid>) -> bool {
    let raw = proc_.name().to_string_lossy();
    let stem = stem_exe(&raw);
    if !stem.eq_ignore_ascii_case("EpicWebHelper") {
        return false;
    }
    if let Some(exe) = proc_.exe() {
        let p = exe.to_string_lossy().to_ascii_lowercase();
        if p.contains("valorant") || p.contains("riot games") {
            return true;
        }
    }
    if let Some(ppid) = proc_.parent() {
        if game_pids.contains(&ppid) {
            return true;
        }
        if let Some(parent_proc) = sys.process(ppid) {
            if let Some(gppid) = parent_proc.parent() {
                if game_pids.contains(&gppid) {
                    return true;
                }
            }
        }
    }
    false
}

/// Blazing-fast (~12 ms) pure-Rust process & RAM scan via sysinfo.
pub fn scan_background_hogs(game_id: &str) -> ScanHogsResponse {
    let is_admin = is_elevated();
    let profile = get_game_profile(game_id);
    let keep_set: HashSet<String> = profile.keep_processes.iter().map(|s| s.to_ascii_lowercase()).collect();

    let catalog = hog_catalog();
    let mut cat_map: HashMap<String, HogMeta> = HashMap::new();
    for m in catalog {
        cat_map.insert(m.name.to_ascii_lowercase(), m);
    }

    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let game_pids = collect_game_pids(&sys);

    // Group matching processes by canonical catalog name
    struct Acc {
        meta: HogMeta,
        count: usize,
        bytes: u64,
        cpu_ms: u64,
        inaccessible: bool,
    }
    let mut grouped: HashMap<&'static str, Acc> = HashMap::new();

    for (pid, proc_) in sys.processes() {
        let raw_name = proc_.name().to_string_lossy();
        let stem = stem_exe(&raw_name);
        let lower = stem.to_ascii_lowercase();
        if let Some(meta) = cat_map.get(&lower) {
            if is_game_owned_epic_helper(&sys, proc_, &game_pids) {
                continue;
            }
            let inaccessible = !is_admin && proc_.exe().is_none();
            let entry = grouped.entry(meta.name).or_insert_with(|| Acc {
                meta: meta.clone(),
                count: 0,
                bytes: 0,
                cpu_ms: 0,
                inaccessible: false,
            });
            entry.count += 1;
            entry.bytes += proc_.memory();
            entry.cpu_ms += process_cpu_ms(pid.as_u32());
            if inaccessible {
                entry.inaccessible = true;
            }
        }
    }

    let mut hogs: Vec<HogEntry> = grouped
        .into_values()
        .map(|acc| {
            let keep_for_game = keep_set.contains(&acc.meta.name.to_ascii_lowercase());
            let needs_admin = acc.inaccessible || (!is_admin && acc.meta.service_name.is_some());
            let default_check = acc.meta.default_check && !keep_for_game && !acc.meta.is_overlay;
            HogEntry {
                name: acc.meta.name.to_string(),
                count: acc.count,
                mb: round1(acc.bytes as f64 / 1_048_576.0),
                cpu_sec: round1(acc.cpu_ms as f64 / 1000.0),
                label: acc.meta.label.to_string(),
                category: acc.meta.category.to_string(),
                is_overlay: acc.meta.is_overlay,
                service_name: acc.meta.service_name.map(|s| s.to_string()),
                needs_admin,
                keep_for_game,
                default_check,
            }
        })
        .collect();

    hogs.sort_by(|a, b| b.mb.partial_cmp(&a.mb).unwrap_or(std::cmp::Ordering::Equal));

    let total_gb = round2(sys.total_memory() as f64 / 1_073_741_824.0);
    let avail_gb = round2(sys.available_memory() as f64 / 1_073_741_824.0);

    ScanHogsResponse {
        is_admin,
        free_ram_gb: avail_gb,
        total_ram_gb: total_gb,
        hogs,
    }
}

pub fn purge_background_hogs(selected_names: &[String]) -> PurgeHogsResponse {
    let is_admin = is_elevated();
    let catalog = hog_catalog();
    let mut cat_map: HashMap<String, HogMeta> = HashMap::new();
    for m in catalog {
        cat_map.insert(m.name.to_ascii_lowercase(), m);
    }

    let mut safe_metas: Vec<HogMeta> = Vec::new();
    for n in selected_names {
        if let Some(m) = cat_map.get(&n.to_ascii_lowercase()) {
            safe_metas.push(m.clone());
        }
    }
    if safe_metas.is_empty() {
        return PurgeHogsResponse {
            is_admin,
            closed_count: 0,
            freed_mb: 0.0,
            still_running: vec![],
            needs_admin: false,
        };
    }

    // Measure before
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let game_pids = collect_game_pids(&sys);
    let target_set: HashSet<String> = safe_metas.iter().map(|m| m.name.to_ascii_lowercase()).collect();

    let mut before_count = 0usize;
    let mut before_bytes = 0u64;
    let mut epic_pids_to_kill = Vec::new();

    for (pid, proc_) in sys.processes() {
        let stem = stem_exe(&proc_.name().to_string_lossy()).to_ascii_lowercase();
        if target_set.contains(&stem) && !is_game_owned_epic_helper(&sys, proc_, &game_pids) {
            before_count += 1;
            before_bytes += proc_.memory();
            if stem == "epicwebhelper" {
                epic_pids_to_kill.push(pid.as_u32());
            }
        }
    }

    // Parents first, then helper children
    let (parents, children): (Vec<_>, Vec<_>) = safe_metas.iter().partition(|m| !m.is_child);

    let kill_meta = |m: &HogMeta| {
        if let Some(svc) = m.service_name {
            let _ = run_cmd("sc.exe", &["stop", svc]);
        }
        if m.name.eq_ignore_ascii_case("EpicWebHelper") {
            for pid in &epic_pids_to_kill {
                let pid_str = pid.to_string();
                let _ = run_cmd("taskkill.exe", &["/F", "/PID", &pid_str]);
            }
        } else {
            let img = format!("{}.exe", m.name);
            let _ = run_cmd("taskkill.exe", &["/F", "/T", "/IM", &img]);
        }
    };

    for m in &parents {
        kill_meta(m);
    }
    if !parents.is_empty() && !children.is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    for m in &children {
        kill_meta(m);
    }

    std::thread::sleep(std::time::Duration::from_millis(350));

    // Re-scan to verify what actually closed
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let game_pids_after = collect_game_pids(&sys);
    let mut after_count = 0usize;
    let mut after_bytes = 0u64;
    let mut still_set: HashSet<String> = HashSet::new();

    for proc_ in sys.processes().values() {
        let raw_stem = stem_exe(&proc_.name().to_string_lossy()).to_string();
        let lower = raw_stem.to_ascii_lowercase();
        if let Some(meta) = cat_map.get(&lower) {
            if target_set.contains(&lower) && !is_game_owned_epic_helper(&sys, proc_, &game_pids_after) {
                after_count += 1;
                after_bytes += proc_.memory();
                still_set.insert(meta.name.to_string());
            }
        }
    }

    let mut still_running: Vec<String> = still_set.into_iter().collect();
    still_running.sort();

    let closed_count = before_count.saturating_sub(after_count);
    let freed_bytes = before_bytes.saturating_sub(after_bytes);

    PurgeHogsResponse {
        is_admin,
        closed_count,
        freed_mb: round1(freed_bytes as f64 / 1_048_576.0),
        needs_admin: !is_admin && !still_running.is_empty(),
        still_running,
    }
}

pub fn launch_game(game_id: &str) -> CmdResult {
    match game_id {
        "valorant" => {
            let riot = r"C:\Riot Games\Riot Client\RiotClientServices.exe";
            if Path::new(riot).exists() {
                let _ = crate::util::hidden_cmd(riot)
                    .args(["--launch-product=valorant", "--launch-patchline=live"])
                    .spawn();
                CmdResult { stdout: "LAUNCHED".into(), stderr: String::new(), code: 0 }
            } else {
                CmdResult { stdout: "NOT_FOUND".into(), stderr: String::new(), code: 0 }
            }
        }
        "cs2" => {
            let _ = run_cmd("cmd.exe", &["/c", "start", "", "steam://rungameid/730"]);
            CmdResult { stdout: "LAUNCHED".into(), stderr: String::new(), code: 0 }
        }
        "fortnite" => {
            let _ = run_cmd("cmd.exe", &["/c", "start", "", "com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true"]);
            CmdResult { stdout: "LAUNCHED".into(), stderr: String::new(), code: 0 }
        }
        "apex" => {
            let _ = run_cmd("cmd.exe", &["/c", "start", "", "steam://rungameid/1172470"]);
            CmdResult { stdout: "LAUNCHED".into(), stderr: String::new(), code: 0 }
        }
        "r6" => {
            let _ = run_cmd("cmd.exe", &["/c", "start", "", "steam://rungameid/359550"]);
            CmdResult { stdout: "LAUNCHED".into(), stderr: String::new(), code: 0 }
        }
        _ => CmdResult { stdout: "UNSUPPORTED".into(), stderr: String::new(), code: 0 },
    }
}
