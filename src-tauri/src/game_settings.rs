use crate::util::{backup_root, bareframe_local_dir, discover_steam_roots, local_appdata, user_home};
use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SettingOption {
    pub value: String,
    pub label: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameSettingField {
    pub key: String,
    pub section: String,
    pub label: String,
    pub category: String,
    pub description: String,
    pub options: Vec<SettingOption>,
    pub current_value: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameSettingsPreset {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub badge_class: String,
    pub summary: String,
    pub values: HashMap<String, String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameSettingsCatalog {
    pub game_id: String,
    pub game_name: String,
    pub short_name: String,
    pub config_format: String,
    pub config_found: bool,
    pub config_paths: Vec<String>,
    pub active_preset_id: Option<String>,
    pub has_backup: bool,
    pub presets: Vec<GameSettingsPreset>,
    pub fields: Vec<GameSettingField>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ApplyGameSettingsInput {
    pub game_id: String,
    pub preset_id: Option<String>,
    pub values: HashMap<String, String>,
    pub restore_backup: Option<bool>,
    pub crosshair_code: Option<String>,
    pub profile_name: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApplyGameSettingsResponse {
    pub game_id: String,
    pub applied_count: usize,
    pub files_updated: usize,
    pub backup_dir: String,
    pub active_preset_id: String,
    pub message: String,
}

fn opt(v: &str, l: &str) -> SettingOption {
    SettingOption {
        value: v.into(),
        label: l.into(),
    }
}

fn map_of(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn state_file_path() -> PathBuf {
    bareframe_local_dir().join("game-settings-state.json")
}

fn stock_backup_dir(game_id: &str) -> PathBuf {
    backup_root().join(format!("game-settings-{}-stock", game_id))
}

fn read_saved_presets() -> HashMap<String, String> {
    fs::read_to_string(state_file_path())
        .ok()
        .and_then(|s| serde_json::from_str::<HashMap<String, String>>(&s).ok())
        .unwrap_or_default()
}

fn write_saved_preset(game_id: &str, preset_id: &str) {
    let mut map = read_saved_presets();
    map.insert(game_id.to_string(), preset_id.to_string());
    let path = state_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = fs::write(path, json);
    }
}

/// Reads LastKnownUser=<PUUID> from VALORANT's RiotLocalMachine.ini so we always target the active account first.
fn read_valorant_last_known_user(config_root: &Path) -> Option<String> {
    let ini = config_root.join("WindowsClient").join("RiotLocalMachine.ini");
    let text = fs::read_to_string(ini).ok()?;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim().eq_ignore_ascii_case("LastKnownUser") {
                let id = v.trim();
                if !id.is_empty() {
                    return Some(id.to_lowercase());
                }
            }
        }
    }
    None
}

fn is_valorant_running() -> bool {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::new(),
    );
    sys.processes().values().any(|p| {
        let n = p.name().to_string_lossy().to_lowercase();
        n == "valorant-win64-shipping.exe" || n == "valorant.exe"
    })
}

/// Discovers real local config files for the requested competitive title.
pub fn discover_config_files(game_id: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    match game_id {
        "valorant" => {
            let root = local_appdata().join("VALORANT").join("Saved").join("Config");
            let active_user = read_valorant_last_known_user(&root);

            // Include machine-wide fallback Config\WindowsClient\GameUserSettings.ini
            let machine_gus = root.join("WindowsClient").join("GameUserSettings.ini");
            if machine_gus.is_file() {
                found.push(machine_gus);
            }

            if let Ok(entries) = fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_dir() {
                        for sub in ["Windows", "WindowsClient"] {
                            for fname in ["RiotUserSettings.ini", "GameUserSettings.ini"] {
                                let ini = p.join(sub).join(fname);
                                if ini.is_file() && !found.contains(&ini) {
                                    found.push(ini);
                                }
                            }
                        }
                    }
                }
            }
            // Prioritize active LastKnownUser account first, then newest modified
            found.sort_by(|a, b| {
                let a_active = active_user
                    .as_deref()
                    .map(|u| a.to_string_lossy().to_lowercase().contains(u))
                    .unwrap_or(false);
                let b_active = active_user
                    .as_deref()
                    .map(|u| b.to_string_lossy().to_lowercase().contains(u))
                    .unwrap_or(false);
                b_active.cmp(&a_active).then_with(|| {
                    let ma = fs::metadata(a).and_then(|m| m.modified()).ok();
                    let mb = fs::metadata(b).and_then(|m| m.modified()).ok();
                    mb.cmp(&ma)
                })
            });
        }
        "cs2" => {
            for steam in discover_steam_roots() {
                let userdata = steam.join("userdata");
                if let Ok(entries) = fs::read_dir(&userdata) {
                    for entry in entries.flatten() {
                        let video = entry
                            .path()
                            .join("730")
                            .join("local")
                            .join("cfg")
                            .join("cs2_video.txt");
                        if video.is_file() && !found.contains(&video) {
                            found.push(video);
                        }
                    }
                }
            }
        }
        "fortnite" => {
            let ini = local_appdata()
                .join("FortniteGame")
                .join("Saved")
                .join("Config")
                .join("WindowsClient")
                .join("GameUserSettings.ini");
            if ini.is_file() {
                found.push(ini);
            }
        }
        "apex" => {
            let cfg = user_home()
                .join("Saved Games")
                .join("Respawn")
                .join("Apex")
                .join("local")
                .join("videoconfig.txt");
            if cfg.is_file() {
                found.push(cfg);
            }
        }
        "r6" => {
            let root = user_home()
                .join("Documents")
                .join("My Games")
                .join("Rainbow Six - Siege");
            if let Ok(entries) = fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let ini = entry.path().join("GameSettings.ini");
                    if ini.is_file() {
                        found.push(ini);
                    }
                }
            }
        }
        _ => {}
    }
    found
}

/// Parses key=value pairs from an INI file (preserving section context).
pub fn parse_ini_values(content: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') || trimmed.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            out.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    out
}

/// Updates or appends INI key=value entries inside their target `[Section]`, preserving comments and order.
pub fn patch_ini_content(
    original: &str,
    updates: &[(String, String, String)], // (section, key, value)
) -> String {
    let eol = if original.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = original.lines().map(|l| l.to_string()).collect();

    for (section, key, value) in updates {
        let sec_header = format!("[{}]", section);
        let mut in_sec = false;
        let mut sec_start: Option<usize> = None;
        let mut sec_end: usize = lines.len();
        let mut replaced = false;

        for (i, line) in lines.iter_mut().enumerate() {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                if in_sec {
                    sec_end = i;
                    break;
                }
                if t.eq_ignore_ascii_case(&sec_header) {
                    in_sec = true;
                    sec_start = Some(i);
                }
                continue;
            }
            if in_sec {
                if let Some((k, _)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case(key) {
                        *line = format!("{}={}", key, value);
                        replaced = true;
                        break;
                    }
                }
            }
        }

        if !replaced {
            if sec_start.is_some() {
                lines.insert(sec_end, format!("{}={}", key, value));
            } else {
                if !lines.is_empty() && !lines.last().unwrap().trim().is_empty() {
                    lines.push(String::new());
                }
                lines.push(sec_header);
                lines.push(format!("{}={}", key, value));
            }
        }
    }

    let mut joined = lines.join(eol);
    joined.push_str(eol);
    joined
}

/// Parses `"key" "value"` pairs from Valve KeyValues (`cs2_video.txt` / Apex `videoconfig.txt`).
pub fn parse_kv_values(content: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Ok(re) = Regex::new(r#""([^"]+)"\s+"([^"]*)""#) {
        for cap in re.captures_iter(content) {
            out.insert(cap[1].to_string(), cap[2].to_string());
        }
    }
    out
}

/// Updates or inserts `"key" "value"` entries inside a Valve KeyValues file.
pub fn patch_kv_content(original: &str, updates: &[(String, String)]) -> String {
    let eol = if original.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = original.lines().map(|l| l.to_string()).collect();

    for (key, value) in updates {
        let mut replaced = false;
        let pattern = format!(r#"^(\s*)"{}"(\s+)"[^"]*""#, regex::escape(key));
        if let Ok(re) = Regex::new(&pattern) {
            for line in lines.iter_mut() {
                if re.is_match(line) {
                    *line = re
                        .replace(line, format!(r#"${{1}}"{}"${{2}}"{}""#, key, value))
                        .to_string();
                    replaced = true;
                    break;
                }
            }
        }
        if !replaced {
            if let Some(close_idx) = lines.iter().rposition(|l| l.trim() == "}") {
                lines.insert(close_idx, format!("\t\"{}\"\t\t\"{}\"", key, value));
            } else {
                lines.push(format!("\t\"{}\"\t\t\"{}\"", key, value));
            }
        }
    }

    let mut joined = lines.join(eol);
    joined.push_str(eol);
    joined
}

fn valorant_spec() -> (&'static str, &'static str, &'static str, Vec<GameSettingField>, Vec<GameSettingsPreset>) {
    let q02 = vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High")];
    let fields = vec![
        GameSettingField {
            key: "PreferredFullscreenMode".into(),
            section: "/Script/ShooterGame.ShooterGameUserSettings".into(),
            label: "Display Mode".into(),
            category: "Display".into(),
            description: "Exclusive Fullscreen minimizes DWM compositor overhead for lowest click-to-photon latency.".into(),
            options: vec![opt("0", "Fullscreen"), opt("1", "Windowed Fullscreen"), opt("2", "Windowed")],
            current_value: None,
        },
        GameSettingField {
            key: "bUseVSync".into(),
            section: "/Script/ShooterGame.ShooterGameUserSettings".into(),
            label: "V-Sync".into(),
            category: "Display".into(),
            description: "Keep Off for competitive play to avoid multi-frame swapchain buffering.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::NvidiaReflexLowLatencySetting".into(),
            section: "Settings".into(),
            label: "NVIDIA Reflex Low Latency".into(),
            category: "Display".into(),
            description: "Slashes render-queue latency; On + Boost keeps GPU clocks up in CPU-bound fights.".into(),
            options: vec![opt("0", "Off"), opt("1", "On"), opt("2", "On + Boost")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::MaterialQuality".into(),
            section: "Settings".into(),
            label: "Material Quality".into(),
            category: "Graphics".into(),
            description: "Controls shader/material detail (RiotUserSettings.ini). Low maximizes FPS.".into(),
            options: q02.clone(),
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::TextureQuality".into(),
            section: "Settings".into(),
            label: "Texture Quality".into(),
            category: "Graphics".into(),
            description: "Controls surface texture resolution. Low frees VRAM; Medium/High is crisp on 8+ GB GPUs.".into(),
            options: q02.clone(),
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::DetailQuality".into(),
            section: "Settings".into(),
            label: "Detail Quality".into(),
            category: "Graphics".into(),
            description: "Low removes non-essential map clutter and particle spikes during executes.".into(),
            options: q02.clone(),
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::UIQuality".into(),
            section: "Settings".into(),
            label: "UI Quality".into(),
            category: "Graphics".into(),
            description: "Controls HUD element sharpness and effects.".into(),
            options: q02,
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::AntiAliasing".into(),
            section: "Settings".into(),
            label: "Anti-Aliasing".into(),
            category: "Graphics".into(),
            description: "None maximizes sharpness & FPS; MSAA 2x/4x smooths jagged distant edges.".into(),
            options: vec![opt("0", "None"), opt("1", "MSAA 2x"), opt("2", "MSAA 4x")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::AnisotropicFiltering".into(),
            section: "Settings".into(),
            label: "Anisotropic Filtering".into(),
            category: "Graphics".into(),
            description: "Improves angled texture clarity with near-zero GPU cost.".into(),
            options: vec![opt("1", "1x"), opt("2", "2x"), opt("4", "4x"), opt("8", "8x"), opt("16", "16x")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresBoolSettingName::VignetteEnabled".into(),
            section: "Settings".into(),
            label: "Vignette".into(),
            category: "Graphics".into(),
            description: "Keep Off for bright peripheral vision around screen edges.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresBoolSettingName::ImproveClarity".into(),
            section: "Settings".into(),
            label: "Improve Clarity".into(),
            category: "Graphics".into(),
            description: "Post-process contrast filter; most pros keep Off for lowest frametime.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::BloomQuality".into(),
            section: "Settings".into(),
            label: "Bloom".into(),
            category: "Graphics".into(),
            description: "Keep Off to eliminate distracting glow on abilities and weapon skins.".into(),
            options: vec![opt("0", "Off"), opt("1", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresBoolSettingName::DisableDistortion".into(),
            section: "Settings".into(),
            label: "Distortion".into(),
            category: "Graphics".into(),
            description: "Keep Off (DisableDistortion=True) to prevent heat/smoke screen distortion.".into(),
            options: vec![opt("True", "Off"), opt("False", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresBoolSettingName::ShadowsEnabled".into(),
            section: "Settings".into(),
            label: "Cast Shadows".into(),
            category: "Graphics".into(),
            description: "Keep Off for higher FPS and lower CPU draw-call overhead.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::PlayerPerfShowFrameRate".into(),
            section: "Settings".into(),
            label: "Client FPS Stat".into(),
            category: "Stats".into(),
            description: "Displays live Client FPS in-game (Text Only is standard across VCT pros).".into(),
            options: vec![opt("0", "Hide"), opt("1", "Text Only"), opt("2", "Graph Only"), opt("3", "Show Both")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::PlayerPerfShowPacketLossPercentage".into(),
            section: "Settings".into(),
            label: "Packet Loss Stat".into(),
            category: "Stats".into(),
            description: "Displays live packet loss percentage so you immediately spot network spikes.".into(),
            options: vec![opt("0", "Hide"), opt("1", "Text Only"), opt("2", "Graph Only"), opt("3", "Show Both")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::PlayerPerfShowFiringErrors".into(),
            section: "Settings".into(),
            label: "Shooting Error Graph".into(),
            category: "Stats".into(),
            description: "Shows movement vs recoil error bars when firing to verify clean counter-strafing.".into(),
            options: vec![opt("0", "Hide"), opt("1", "Text Only"), opt("2", "Graph Only"), opt("3", "Show Both")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresIntSettingName::PlayerPerfShowNetworkRTT".into(),
            section: "Settings".into(),
            label: "Network RTT Stat".into(),
            category: "Stats".into(),
            description: "Displays real-time round-trip server ping (ms) in the HUD.".into(),
            options: vec![opt("0", "Hide"), opt("1", "Text Only"), opt("2", "Graph Only"), opt("3", "Show Both")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresBoolSettingName::EnableInstabilityIndicators".into(),
            section: "Settings".into(),
            label: "Instability Indicators".into(),
            category: "Stats".into(),
            description: "Shows network/FPS warning icons in the corner during instability.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresBoolSettingName::LimitFramerateInMenu".into(),
            section: "Settings".into(),
            label: "Limit FPS in Menus".into(),
            category: "Display".into(),
            description: "Off keeps menus snappy; On reduces idle GPU fan noise while queuing.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "EAresBoolSettingName::LimitFramerateOnBattery".into(),
            section: "Settings".into(),
            label: "Limit FPS on Battery".into(),
            category: "Display".into(),
            description: "Keep Off to avoid accidental FPS throttling on gaming laptops.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
    ];

    let presets = vec![
        GameSettingsPreset {
            id: "pro".into(),
            name: "Performance".into(),
            tag: "Max FPS".into(),
            badge_class: "pill-red".into(),
            summary: "Fullscreen, V-Sync Off, Reflex On + Boost, all graphics Low, and clean pro HUD stats.".into(),
            values: map_of(&[
                ("PreferredFullscreenMode", "0"), ("bUseVSync", "False"),
                ("EAresIntSettingName::NvidiaReflexLowLatencySetting", "2"),
                ("EAresIntSettingName::MaterialQuality", "0"), ("EAresIntSettingName::TextureQuality", "0"),
                ("EAresIntSettingName::DetailQuality", "0"), ("EAresIntSettingName::UIQuality", "0"),
                ("EAresIntSettingName::AntiAliasing", "0"), ("EAresIntSettingName::AnisotropicFiltering", "1"),
                ("EAresBoolSettingName::VignetteEnabled", "False"), ("EAresBoolSettingName::ImproveClarity", "False"),
                ("EAresIntSettingName::BloomQuality", "0"), ("EAresBoolSettingName::DisableDistortion", "True"),
                ("EAresBoolSettingName::ShadowsEnabled", "False"),
                ("EAresIntSettingName::PlayerPerfShowFrameRate", "1"),
                ("EAresIntSettingName::PlayerPerfShowPacketLossPercentage", "1"),
                ("EAresIntSettingName::PlayerPerfShowFiringErrors", "1"),
                ("EAresIntSettingName::PlayerPerfShowNetworkRTT", "1"),
                ("EAresBoolSettingName::EnableInstabilityIndicators", "False"),
                ("EAresBoolSettingName::LimitFramerateInMenu", "False"),
                ("EAresBoolSettingName::LimitFramerateOnBattery", "False"),
            ]),
        },
        GameSettingsPreset {
            id: "balanced".into(),
            name: "Balanced".into(),
            tag: "Recommended".into(),
            badge_class: "pill-ok".into(),
            summary: "Low clutter with MSAA 4x and 4x Anisotropic Filtering for crisp distant angles.".into(),
            values: map_of(&[
                ("PreferredFullscreenMode", "0"), ("bUseVSync", "False"),
                ("EAresIntSettingName::NvidiaReflexLowLatencySetting", "2"),
                ("EAresIntSettingName::MaterialQuality", "0"), ("EAresIntSettingName::TextureQuality", "0"),
                ("EAresIntSettingName::DetailQuality", "0"), ("EAresIntSettingName::UIQuality", "0"),
                ("EAresIntSettingName::AntiAliasing", "2"), ("EAresIntSettingName::AnisotropicFiltering", "4"),
                ("EAresBoolSettingName::VignetteEnabled", "False"), ("EAresBoolSettingName::ImproveClarity", "False"),
                ("EAresIntSettingName::BloomQuality", "0"), ("EAresBoolSettingName::DisableDistortion", "True"),
                ("EAresBoolSettingName::ShadowsEnabled", "False"),
                ("EAresIntSettingName::PlayerPerfShowFrameRate", "1"),
                ("EAresIntSettingName::PlayerPerfShowPacketLossPercentage", "1"),
                ("EAresIntSettingName::PlayerPerfShowFiringErrors", "1"),
                ("EAresIntSettingName::PlayerPerfShowNetworkRTT", "1"),
                ("EAresBoolSettingName::EnableInstabilityIndicators", "False"),
                ("EAresBoolSettingName::LimitFramerateInMenu", "False"),
                ("EAresBoolSettingName::LimitFramerateOnBattery", "False"),
            ]),
        },
        GameSettingsPreset {
            id: "visibility".into(),
            name: "Visual".into(),
            tag: "Sharp visuals".into(),
            badge_class: "pill-opt".into(),
            summary: "Medium materials, High textures, MSAA 4x & 8x AF while keeping bloom and shadows off.".into(),
            values: map_of(&[
                ("PreferredFullscreenMode", "0"), ("bUseVSync", "False"),
                ("EAresIntSettingName::NvidiaReflexLowLatencySetting", "2"),
                ("EAresIntSettingName::MaterialQuality", "1"), ("EAresIntSettingName::TextureQuality", "2"),
                ("EAresIntSettingName::DetailQuality", "0"), ("EAresIntSettingName::UIQuality", "1"),
                ("EAresIntSettingName::AntiAliasing", "2"), ("EAresIntSettingName::AnisotropicFiltering", "8"),
                ("EAresBoolSettingName::VignetteEnabled", "False"), ("EAresBoolSettingName::ImproveClarity", "False"),
                ("EAresIntSettingName::BloomQuality", "0"), ("EAresBoolSettingName::DisableDistortion", "True"),
                ("EAresBoolSettingName::ShadowsEnabled", "False"),
                ("EAresIntSettingName::PlayerPerfShowFrameRate", "1"),
                ("EAresIntSettingName::PlayerPerfShowPacketLossPercentage", "0"),
                ("EAresIntSettingName::PlayerPerfShowFiringErrors", "0"),
                ("EAresIntSettingName::PlayerPerfShowNetworkRTT", "1"),
                ("EAresBoolSettingName::EnableInstabilityIndicators", "False"),
                ("EAresBoolSettingName::LimitFramerateInMenu", "False"),
                ("EAresBoolSettingName::LimitFramerateOnBattery", "False"),
            ]),
        },
        GameSettingsPreset {
            id: "stock".into(),
            name: "Default".into(),
            tag: "Restore".into(),
            badge_class: "pill-neutral".into(),
            summary: "Restores your original pre-BareFrame RiotUserSettings.ini & GameUserSettings.ini backup.".into(),
            values: map_of(&[
                ("PreferredFullscreenMode", "0"), ("bUseVSync", "False"),
                ("EAresIntSettingName::NvidiaReflexLowLatencySetting", "1"),
                ("EAresIntSettingName::MaterialQuality", "2"), ("EAresIntSettingName::TextureQuality", "2"),
                ("EAresIntSettingName::DetailQuality", "2"), ("EAresIntSettingName::UIQuality", "2"),
                ("EAresIntSettingName::AntiAliasing", "2"), ("EAresIntSettingName::AnisotropicFiltering", "4"),
                ("EAresBoolSettingName::VignetteEnabled", "False"), ("EAresBoolSettingName::ImproveClarity", "False"),
                ("EAresIntSettingName::BloomQuality", "1"), ("EAresBoolSettingName::DisableDistortion", "False"),
                ("EAresBoolSettingName::ShadowsEnabled", "True"),
                ("EAresIntSettingName::PlayerPerfShowFrameRate", "0"),
                ("EAresIntSettingName::PlayerPerfShowPacketLossPercentage", "0"),
                ("EAresIntSettingName::PlayerPerfShowFiringErrors", "0"),
                ("EAresIntSettingName::PlayerPerfShowNetworkRTT", "0"),
                ("EAresBoolSettingName::EnableInstabilityIndicators", "True"),
                ("EAresBoolSettingName::LimitFramerateInMenu", "False"),
                ("EAresBoolSettingName::LimitFramerateOnBattery", "True"),
            ]),
        },
    ];

    ("VALORANT", "VALORANT", "RiotUserSettings.ini + GameUserSettings.ini", fields, presets)
}

fn cs2_spec() -> (&'static str, &'static str, &'static str, Vec<GameSettingField>, Vec<GameSettingsPreset>) {
    let fields = vec![
        GameSettingField {
            key: "setting.mat_vsync".into(),
            section: "video.cfg".into(),
            label: "Wait for Vertical Sync".into(),
            category: "Display".into(),
            description: "Keep Disabled in CS2 to prevent input latency spikes.".into(),
            options: vec![opt("0", "Disabled"), opt("1", "Enabled")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.r_low_latency".into(),
            section: "video.cfg".into(),
            label: "NVIDIA Reflex Low Latency".into(),
            category: "Latency".into(),
            description: "Enabled + Boost keeps GPU clocks up and minimizes render queue latency.".into(),
            options: vec![opt("0", "Disabled"), opt("1", "Enabled"), opt("2", "Enabled + Boost")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.msaa_samples".into(),
            section: "video.cfg".into(),
            label: "Multisampling Anti-Aliasing (MSAA)".into(),
            category: "Graphics".into(),
            description: "2x or 4x MSAA keeps distant heads crisp without TAA blur; None maximizes raw GPU FPS.".into(),
            options: vec![opt("0", "None"), opt("2", "2x MSAA"), opt("4", "4x MSAA"), opt("8", "8x MSAA")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.r_csgo_csm_shadows".into(),
            section: "video.cfg".into(),
            label: "Global Shadow Quality".into(),
            category: "Competitive Visibility".into(),
            description: "High preserves dynamic player shadows around corners (widely used by CS2 pros).".into(),
            options: vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High"), opt("3", "Very High")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.shaderquality".into(),
            section: "video.cfg".into(),
            label: "Shader Detail".into(),
            category: "Graphics".into(),
            description: "Low significantly reduces smoke/molotov frame drops.".into(),
            options: vec![opt("0", "Low"), opt("1", "High")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.r_particle_detail".into(),
            section: "video.cfg".into(),
            label: "Particle Detail".into(),
            category: "Graphics".into(),
            description: "Low keeps molotovs and HE grenades smooth and easier to see through.".into(),
            options: vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High"), opt("3", "Very High")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.r_aoproxy_enable".into(),
            section: "video.cfg".into(),
            label: "Ambient Occlusion".into(),
            category: "Graphics".into(),
            description: "Disabled maximizes FPS; Medium adds subtle player shadow contact cues.".into(),
            options: vec![opt("0", "Disabled"), opt("1", "Medium"), opt("2", "High")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.r_texturefilteringmode".into(),
            section: "video.cfg".into(),
            label: "Texture Filtering Mode".into(),
            category: "Graphics".into(),
            description: "Bilinear or Trilinear is fastest; 4x Anisotropic sharpens angled floor textures.".into(),
            options: vec![opt("0", "Bilinear"), opt("1", "Trilinear"), opt("2", "Anisotropic 2x"), opt("3", "Anisotropic 4x"), opt("4", "Anisotropic 8x")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.r_high_dynamic_range".into(),
            section: "video.cfg".into(),
            label: "High Dynamic Range (HDR)".into(),
            category: "Graphics".into(),
            description: "Performance boosts FPS; Quality avoids dithering artifacts on bright walls.".into(),
            options: vec![opt("0", "Performance"), opt("1", "Quality")],
            current_value: None,
        },
    ];

    let presets = vec![
        GameSettingsPreset {
            id: "pro".into(),
            name: "Performance".into(),
            tag: "LAN meta".into(),
            badge_class: "pill-red".into(),
            summary: "Reflex Enabled + Boost, High shadows for corner peeks, 4x MSAA clarity, and Low shaders/particles.".into(),
            values: map_of(&[
                ("setting.mat_vsync", "0"), ("setting.r_low_latency", "2"), ("setting.msaa_samples", "4"),
                ("setting.r_csgo_csm_shadows", "2"), ("setting.shaderquality", "0"), ("setting.r_particle_detail", "0"),
                ("setting.r_aoproxy_enable", "0"), ("setting.r_texturefilteringmode", "1"), ("setting.r_high_dynamic_range", "1"),
            ]),
        },
        GameSettingsPreset {
            id: "balanced".into(),
            name: "Balanced".into(),
            tag: "Lowest GPU load".into(),
            badge_class: "pill-ok".into(),
            summary: "2x MSAA, Performance HDR, Bilinear filtering, and all heavy effects disabled for older/mid-range GPUs.".into(),
            values: map_of(&[
                ("setting.mat_vsync", "0"), ("setting.r_low_latency", "2"), ("setting.msaa_samples", "2"),
                ("setting.r_csgo_csm_shadows", "1"), ("setting.shaderquality", "0"), ("setting.r_particle_detail", "0"),
                ("setting.r_aoproxy_enable", "0"), ("setting.r_texturefilteringmode", "0"), ("setting.r_high_dynamic_range", "0"),
            ]),
        },
        GameSettingsPreset {
            id: "visibility".into(),
            name: "Visual".into(),
            tag: "Crisp edges".into(),
            badge_class: "pill-opt".into(),
            summary: "4x MSAA, 4x Anisotropic filtering, Medium Ambient Occlusion, and High shadows.".into(),
            values: map_of(&[
                ("setting.mat_vsync", "0"), ("setting.r_low_latency", "1"), ("setting.msaa_samples", "4"),
                ("setting.r_csgo_csm_shadows", "2"), ("setting.shaderquality", "0"), ("setting.r_particle_detail", "1"),
                ("setting.r_aoproxy_enable", "1"), ("setting.r_texturefilteringmode", "3"), ("setting.r_high_dynamic_range", "1"),
            ]),
        },
        GameSettingsPreset {
            id: "stock".into(),
            name: "Default".into(),
            tag: "Restore".into(),
            badge_class: "pill-neutral".into(),
            summary: "Restores your original cs2_video.txt backup or standard Valve defaults.".into(),
            values: map_of(&[
                ("setting.mat_vsync", "0"), ("setting.r_low_latency", "1"), ("setting.msaa_samples", "4"),
                ("setting.r_csgo_csm_shadows", "2"), ("setting.shaderquality", "1"), ("setting.r_particle_detail", "2"),
                ("setting.r_aoproxy_enable", "1"), ("setting.r_texturefilteringmode", "3"), ("setting.r_high_dynamic_range", "1"),
            ]),
        },
    ];

    ("Counter-Strike 2", "CS2", "Source 2 KeyValues (cs2_video.txt)", fields, presets)
}

fn fortnite_spec() -> (&'static str, &'static str, &'static str, Vec<GameSettingField>, Vec<GameSettingsPreset>) {
    let q03 = vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High"), opt("3", "Epic")];
    let fields = vec![
        GameSettingField {
            key: "PreferredRHI".into(),
            section: "/Script/FortniteGame.FortGameUserSettings".into(),
            label: "Rendering Mode".into(),
            category: "Renderer".into(),
            description: "Performance Mode delivers lowest input latency & highest endgame FPS; DX12 suits modern AMD/NVIDIA GPUs.".into(),
            options: vec![
                opt("es31", "Performance Mode (Lower Graphical Fidelity)"),
                opt("dx12", "DirectX 12"),
                opt("dx11", "DirectX 11"),
            ],
            current_value: None,
        },
        GameSettingField {
            key: "bUseVSync".into(),
            section: "/Script/FortniteGame.FortGameUserSettings".into(),
            label: "V-Sync".into(),
            category: "Display".into(),
            description: "Keep Off for instant build/edit response.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "bLatencyTweak2".into(),
            section: "/Script/FortniteGame.FortGameUserSettings".into(),
            label: "NVIDIA Reflex Low Latency".into(),
            category: "Latency".into(),
            description: "On + Boost reduces render queue delay in stacked endgame zones.".into(),
            options: vec![opt("0", "Off"), opt("1", "On"), opt("2", "On + Boost")],
            current_value: None,
        },
        GameSettingField {
            key: "bAllowMultithreadedRendering".into(),
            section: "/Script/FortniteGame.FortGameUserSettings".into(),
            label: "Allow Multithreaded Rendering".into(),
            category: "CPU".into(),
            description: "Keep On for all 4+ core CPUs to parallelize draw calls.".into(),
            options: vec![opt("True", "On"), opt("False", "Off")],
            current_value: None,
        },
        GameSettingField {
            key: "bShowGrass".into(),
            section: "/Script/FortniteGame.FortGameUserSettings".into(),
            label: "Show Grass".into(),
            category: "Visibility".into(),
            description: "False removes dense ground grass for cleaner enemy spotting.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "bMotionBlur".into(),
            section: "/Script/FortniteGame.FortGameUserSettings".into(),
            label: "Motion Blur".into(),
            category: "Visibility".into(),
            description: "Keep Off for crisp 180-degree flicks and box fights.".into(),
            options: vec![opt("False", "Off"), opt("True", "On")],
            current_value: None,
        },
        GameSettingField {
            key: "sg.ViewDistanceQuality".into(),
            section: "ScalabilityGroups".into(),
            label: "View Distance".into(),
            category: "Graphics".into(),
            description: "Near maximizes FPS; Medium/Far helps spot distant builds and loot.".into(),
            options: vec![opt("0", "Near"), opt("1", "Medium"), opt("2", "Far"), opt("3", "Epic")],
            current_value: None,
        },
        GameSettingField {
            key: "sg.ShadowQuality".into(),
            section: "ScalabilityGroups".into(),
            label: "Shadows".into(),
            category: "Graphics".into(),
            description: "Off/Low massively boosts FPS and brightens dark interiors.".into(),
            options: q03.clone(),
            current_value: None,
        },
        GameSettingField {
            key: "sg.TextureQuality".into(),
            section: "ScalabilityGroups".into(),
            label: "Textures".into(),
            category: "Graphics".into(),
            description: "Low uses minimal VRAM; Medium keeps crisp builds.".into(),
            options: q03.clone(),
            current_value: None,
        },
        GameSettingField {
            key: "sg.EffectsQuality".into(),
            section: "ScalabilityGroups".into(),
            label: "Effects".into(),
            category: "Graphics".into(),
            description: "Low eliminates heavy storm & explosion stutters.".into(),
            options: q03.clone(),
            current_value: None,
        },
        GameSettingField {
            key: "sg.PostProcessQuality".into(),
            section: "ScalabilityGroups".into(),
            label: "Post Processing".into(),
            category: "Graphics".into(),
            description: "Low disables bloom and screen-space shaders.".into(),
            options: q03,
            current_value: None,
        },
    ];

    let presets = vec![
        GameSettingsPreset {
            id: "pro".into(),
            name: "Performance".into(),
            tag: "Max FPS".into(),
            badge_class: "pill-red".into(),
            summary: "Performance Mode (es31), Reflex On+Boost, Grass & Motion Blur Off, Low shadows/effects.".into(),
            values: map_of(&[
                ("PreferredRHI", "es31"), ("bUseVSync", "False"), ("bLatencyTweak2", "2"),
                ("bAllowMultithreadedRendering", "True"), ("bShowGrass", "False"), ("bMotionBlur", "False"),
                ("sg.ViewDistanceQuality", "1"), ("sg.ShadowQuality", "0"), ("sg.TextureQuality", "0"),
                ("sg.EffectsQuality", "0"), ("sg.PostProcessQuality", "0"),
            ]),
        },
        GameSettingsPreset {
            id: "balanced".into(),
            name: "Balanced".into(),
            tag: "Recommended".into(),
            badge_class: "pill-ok".into(),
            summary: "DirectX 12 with Reflex On+Boost, Far View Distance, and Low shadows/effects for smooth frame pacing.".into(),
            values: map_of(&[
                ("PreferredRHI", "dx12"), ("bUseVSync", "False"), ("bLatencyTweak2", "2"),
                ("bAllowMultithreadedRendering", "True"), ("bShowGrass", "False"), ("bMotionBlur", "False"),
                ("sg.ViewDistanceQuality", "2"), ("sg.ShadowQuality", "0"), ("sg.TextureQuality", "1"),
                ("sg.EffectsQuality", "0"), ("sg.PostProcessQuality", "0"),
            ]),
        },
        GameSettingsPreset {
            id: "visibility".into(),
            name: "Visual".into(),
            tag: "Sharp visuals".into(),
            badge_class: "pill-opt".into(),
            summary: "DX12 with High textures & Far view distance while keeping motion blur, grass, and heavy shadows off.".into(),
            values: map_of(&[
                ("PreferredRHI", "dx12"), ("bUseVSync", "False"), ("bLatencyTweak2", "1"),
                ("bAllowMultithreadedRendering", "True"), ("bShowGrass", "False"), ("bMotionBlur", "False"),
                ("sg.ViewDistanceQuality", "2"), ("sg.ShadowQuality", "1"), ("sg.TextureQuality", "2"),
                ("sg.EffectsQuality", "1"), ("sg.PostProcessQuality", "0"),
            ]),
        },
        GameSettingsPreset {
            id: "stock".into(),
            name: "Default".into(),
            tag: "Restore".into(),
            badge_class: "pill-neutral".into(),
            summary: "Restores your original Fortnite GameUserSettings.ini backup or default DX12 High settings.".into(),
            values: map_of(&[
                ("PreferredRHI", "dx12"), ("bUseVSync", "False"), ("bLatencyTweak2", "1"),
                ("bAllowMultithreadedRendering", "True"), ("bShowGrass", "True"), ("bMotionBlur", "False"),
                ("sg.ViewDistanceQuality", "2"), ("sg.ShadowQuality", "2"), ("sg.TextureQuality", "2"),
                ("sg.EffectsQuality", "2"), ("sg.PostProcessQuality", "2"),
            ]),
        },
    ];

    ("Fortnite", "Fortnite", "UE5 INI (GameUserSettings.ini)", fields, presets)
}

fn apex_spec() -> (&'static str, &'static str, &'static str, Vec<GameSettingField>, Vec<GameSettingsPreset>) {
    let fields = vec![
        GameSettingField {
            key: "setting.mat_vsync_mode".into(),
            section: "VideoConfig".into(),
            label: "V-Sync".into(),
            category: "Display".into(),
            description: "Keep Disabled to avoid input lag during tracking and tap-strafing.".into(),
            options: vec![opt("0", "Disabled"), opt("1", "Triple Buffered"), opt("2", "Adaptive")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.dvs_enable".into(),
            section: "VideoConfig".into(),
            label: "Adaptive Resolution FPS Target".into(),
            category: "Display".into(),
            description: "Disabled keeps crisp native resolution at all ranges.".into(),
            options: vec![opt("0", "Disabled"), opt("1", "Enabled")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.mat_antialias_mode".into(),
            section: "VideoConfig".into(),
            label: "Anti-Aliasing (TSAA)".into(),
            category: "Graphics".into(),
            description: "None eliminates TSAA motion blur; TSAA softens jagged edges.".into(),
            options: vec![opt("0", "None"), opt("12", "TSAA")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.stream_memory".into(),
            section: "VideoConfig".into(),
            label: "Texture Streaming Budget".into(),
            category: "VRAM".into(),
            description: "2–3 GB gives crisp textures without starving VRAM on 8 GB cards; None maximizes raw FPS.".into(),
            options: vec![
                opt("0", "None (0 GB)"),
                opt("160000", "Very Low (2 GB)"),
                opt("300000", "Low (2–3 GB)"),
                opt("600000", "High (4 GB)"),
                opt("1000000", "Very High (6 GB)"),
            ],
            current_value: None,
        },
        GameSettingField {
            key: "setting.mat_forceaniso".into(),
            section: "VideoConfig".into(),
            label: "Texture Filtering".into(),
            category: "Graphics".into(),
            description: "Bilinear is fastest; 4x Anisotropic sharpens ground surfaces.".into(),
            options: vec![opt("0", "Bilinear"), opt("1", "Trilinear"), opt("2", "Anisotropic 2x"), opt("4", "Anisotropic 4x"), opt("8", "Anisotropic 8x")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.csm_enabled".into(),
            section: "VideoConfig".into(),
            label: "Dynamic Sun Shadows".into(),
            category: "Graphics".into(),
            description: "Disabling cascaded shadows removes one of Apex’s heaviest GPU/CPU costs.".into(),
            options: vec![opt("0", "Disabled"), opt("1", "Enabled")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.r_volumetric_lighting_enabled".into(),
            section: "VideoConfig".into(),
            label: "Volumetric Lighting".into(),
            category: "Visibility".into(),
            description: "Disabled removes haze/god-rays and boosts outdoor FPS.".into(),
            options: vec![opt("0", "Disabled"), opt("1", "Enabled")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.r_lod_switch_scale".into(),
            section: "VideoConfig".into(),
            label: "Model Detail (LOD Scale)".into(),
            category: "Graphics".into(),
            description: "0.6 is Low; 1.0 keeps full player/map geometry at range.".into(),
            options: vec![opt("0.6", "Low (0.6)"), opt("0.8", "Medium (0.8)"), opt("1.0", "High (1.0)")],
            current_value: None,
        },
        GameSettingField {
            key: "setting.ragdoll_maxcount".into(),
            section: "VideoConfig".into(),
            label: "Ragdolls".into(),
            category: "CPU".into(),
            description: "Low reduces physics CPU overhead during multi-squad fights.".into(),
            options: vec![opt("0", "Low"), opt("4", "Medium"), opt("8", "High")],
            current_value: None,
        },
    ];

    let presets = vec![
        GameSettingsPreset {
            id: "pro".into(),
            name: "Performance".into(),
            tag: "Max FPS".into(),
            badge_class: "pill-red".into(),
            summary: "V-Sync/TSAA/Shadows/Volumetrics Off with Low streaming budget for locked high-refresh tracking.".into(),
            values: map_of(&[
                ("setting.mat_vsync_mode", "0"), ("setting.dvs_enable", "0"), ("setting.mat_antialias_mode", "0"),
                ("setting.stream_memory", "300000"), ("setting.mat_forceaniso", "0"), ("setting.csm_enabled", "0"),
                ("setting.r_volumetric_lighting_enabled", "0"), ("setting.r_lod_switch_scale", "0.6"), ("setting.ragdoll_maxcount", "0"),
            ]),
        },
        GameSettingsPreset {
            id: "balanced".into(),
            name: "Balanced".into(),
            tag: "Recommended".into(),
            badge_class: "pill-ok".into(),
            summary: "Sharp 4 GB textures, 4x Anisotropic filtering, and Medium LOD with heavy shadows & haze disabled.".into(),
            values: map_of(&[
                ("setting.mat_vsync_mode", "0"), ("setting.dvs_enable", "0"), ("setting.mat_antialias_mode", "0"),
                ("setting.stream_memory", "600000"), ("setting.mat_forceaniso", "4"), ("setting.csm_enabled", "0"),
                ("setting.r_volumetric_lighting_enabled", "0"), ("setting.r_lod_switch_scale", "0.8"), ("setting.ragdoll_maxcount", "4"),
            ]),
        },
        GameSettingsPreset {
            id: "visibility".into(),
            name: "Visual".into(),
            tag: "Smooth edges".into(),
            badge_class: "pill-opt".into(),
            summary: "TSAA + High LOD + 6 GB textures while keeping V-Sync and volumetric haze disabled.".into(),
            values: map_of(&[
                ("setting.mat_vsync_mode", "0"), ("setting.dvs_enable", "0"), ("setting.mat_antialias_mode", "12"),
                ("setting.stream_memory", "1000000"), ("setting.mat_forceaniso", "8"), ("setting.csm_enabled", "1"),
                ("setting.r_volumetric_lighting_enabled", "0"), ("setting.r_lod_switch_scale", "1.0"), ("setting.ragdoll_maxcount", "4"),
            ]),
        },
        GameSettingsPreset {
            id: "stock".into(),
            name: "Default".into(),
            tag: "Restore".into(),
            badge_class: "pill-neutral".into(),
            summary: "Restores your original videoconfig.txt backup or standard Respawn defaults.".into(),
            values: map_of(&[
                ("setting.mat_vsync_mode", "0"), ("setting.dvs_enable", "0"), ("setting.mat_antialias_mode", "12"),
                ("setting.stream_memory", "600000"), ("setting.mat_forceaniso", "4"), ("setting.csm_enabled", "1"),
                ("setting.r_volumetric_lighting_enabled", "1"), ("setting.r_lod_switch_scale", "1.0"), ("setting.ragdoll_maxcount", "8"),
            ]),
        },
    ];

    ("Apex Legends", "Apex", "Source KeyValues (videoconfig.txt)", fields, presets)
}

fn r6_spec() -> (&'static str, &'static str, &'static str, Vec<GameSettingField>, Vec<GameSettingsPreset>) {
    let fields = vec![
        GameSettingField {
            key: "WindowMode".into(),
            section: "DISPLAY_SETTINGS".into(),
            label: "Display Mode".into(),
            category: "Display".into(),
            description: "Fullscreen minimizes compositor latency for pixel peeks.".into(),
            options: vec![opt("0", "Fullscreen"), opt("1", "Windowed"), opt("2", "Borderless")],
            current_value: None,
        },
        GameSettingField {
            key: "VSync".into(),
            section: "DISPLAY_SETTINGS".into(),
            label: "V-Sync".into(),
            category: "Display".into(),
            description: "Keep Off for competitive Siege.".into(),
            options: vec![opt("0", "Off"), opt("1", "1 Frame"), opt("2", "2 Frames")],
            current_value: None,
        },
        GameSettingField {
            key: "NVIDIA_Reflex".into(),
            section: "DISPLAY_SETTINGS".into(),
            label: "NVIDIA Reflex Low Latency".into(),
            category: "Latency".into(),
            description: "On + Boost reduces system latency during gunfights.".into(),
            options: vec![opt("0", "Off"), opt("1", "On"), opt("2", "On + Boost")],
            current_value: None,
        },
        GameSettingField {
            key: "TextureQuality".into(),
            section: "HARDWARE_SETTINGS".into(),
            label: "Texture Quality".into(),
            category: "Graphics".into(),
            description: "Medium or High keeps callouts and gadgets sharp with minimal FPS cost.".into(),
            options: vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High"), opt("3", "Very High")],
            current_value: None,
        },
        GameSettingField {
            key: "LODQuality".into(),
            section: "HARDWARE_SETTINGS".into(),
            label: "LOD Quality".into(),
            category: "Competitive Visibility".into(),
            description: "Ultra ensures operators and drone holes never simplify at long hallway ranges.".into(),
            options: vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High"), opt("3", "Ultra")],
            current_value: None,
        },
        GameSettingField {
            key: "ShadowQuality".into(),
            section: "HARDWARE_SETTINGS".into(),
            label: "Shadow Quality".into(),
            category: "Competitive Visibility".into(),
            description: "Medium enables dynamic player shadows (key intel on doorways) without Very High GPU cost.".into(),
            options: vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High"), opt("3", "Very High")],
            current_value: None,
        },
        GameSettingField {
            key: "ShadingQuality".into(),
            section: "HARDWARE_SETTINGS".into(),
            label: "Shading Quality".into(),
            category: "Graphics".into(),
            description: "Low keeps dark corners brighter and boosts frame rates.".into(),
            options: vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High")],
            current_value: None,
        },
        GameSettingField {
            key: "ReflectionQuality".into(),
            section: "HARDWARE_SETTINGS".into(),
            label: "Reflection Quality".into(),
            category: "Graphics".into(),
            description: "Low removes distracting glossy glare.".into(),
            options: vec![opt("0", "Low"), opt("1", "Medium"), opt("2", "High")],
            current_value: None,
        },
        GameSettingField {
            key: "AmbientOcclusion".into(),
            section: "HARDWARE_SETTINGS".into(),
            label: "Ambient Occlusion".into(),
            category: "Graphics".into(),
            description: "Off maximizes FPS and keeps corners readable.".into(),
            options: vec![opt("0", "Off"), opt("1", "SSBC"), opt("2", "HBAO+")],
            current_value: None,
        },
        GameSettingField {
            key: "LensEffects".into(),
            section: "HARDWARE_SETTINGS".into(),
            label: "Lens Effects (Bloom / Flare)".into(),
            category: "Visibility".into(),
            description: "Off eliminates blinding bloom when peeking outside windows.".into(),
            options: vec![opt("0", "Off"), opt("1", "Bloom"), opt("2", "Bloom + Lens Flare")],
            current_value: None,
        },
        GameSettingField {
            key: "ZoomInDepthOfField".into(),
            section: "HARDWARE_SETTINGS".into(),
            label: "Zoom-In Depth of Field".into(),
            category: "Visibility".into(),
            description: "Off keeps peripheral vision sharp while holding ADS angles.".into(),
            options: vec![opt("0", "Off"), opt("1", "On")],
            current_value: None,
        },
    ];

    let presets = vec![
        GameSettingsPreset {
            id: "pro".into(),
            name: "Performance".into(),
            tag: "Max intel + FPS".into(),
            badge_class: "pill-red".into(),
            summary: "Medium shadows (dynamic player shadows), Ultra LOD, Reflex On+Boost, and Lens/DoF/AO Off.".into(),
            values: map_of(&[
                ("WindowMode", "0"), ("VSync", "0"), ("NVIDIA_Reflex", "2"),
                ("TextureQuality", "1"), ("LODQuality", "3"), ("ShadowQuality", "1"),
                ("ShadingQuality", "0"), ("ReflectionQuality", "0"), ("AmbientOcclusion", "0"),
                ("LensEffects", "0"), ("ZoomInDepthOfField", "0"),
            ]),
        },
        GameSettingsPreset {
            id: "balanced".into(),
            name: "Balanced".into(),
            tag: "Lowest GPU load".into(),
            badge_class: "pill-ok".into(),
            summary: "Low textures, Low shadows, Medium LOD, and all post-processing off for older GPUs.".into(),
            values: map_of(&[
                ("WindowMode", "0"), ("VSync", "0"), ("NVIDIA_Reflex", "2"),
                ("TextureQuality", "0"), ("LODQuality", "1"), ("ShadowQuality", "0"),
                ("ShadingQuality", "0"), ("ReflectionQuality", "0"), ("AmbientOcclusion", "0"),
                ("LensEffects", "0"), ("ZoomInDepthOfField", "0"),
            ]),
        },
        GameSettingsPreset {
            id: "visibility".into(),
            name: "Visual".into(),
            tag: "Sharp visuals".into(),
            badge_class: "pill-opt".into(),
            summary: "High textures, Ultra LOD, High shadows, while keeping Lens Effects & Zoom DoF disabled.".into(),
            values: map_of(&[
                ("WindowMode", "0"), ("VSync", "0"), ("NVIDIA_Reflex", "1"),
                ("TextureQuality", "2"), ("LODQuality", "3"), ("ShadowQuality", "2"),
                ("ShadingQuality", "1"), ("ReflectionQuality", "0"), ("AmbientOcclusion", "0"),
                ("LensEffects", "0"), ("ZoomInDepthOfField", "0"),
            ]),
        },
        GameSettingsPreset {
            id: "stock".into(),
            name: "Default".into(),
            tag: "Restore".into(),
            badge_class: "pill-neutral".into(),
            summary: "Restores your original GameSettings.ini backup or Ubisoft defaults.".into(),
            values: map_of(&[
                ("WindowMode", "0"), ("VSync", "0"), ("NVIDIA_Reflex", "1"),
                ("TextureQuality", "2"), ("LODQuality", "2"), ("ShadowQuality", "2"),
                ("ShadingQuality", "1"), ("ReflectionQuality", "1"), ("AmbientOcclusion", "1"),
                ("LensEffects", "1"), ("ZoomInDepthOfField", "0"),
            ]),
        },
    ];

    ("Rainbow Six Siege", "R6 Siege", "AnvilNext INI (GameSettings.ini)", fields, presets)
}

fn is_kv_game(game_id: &str) -> bool {
    matches!(game_id, "cs2" | "apex")
}

pub fn get_game_settings_catalog(game_id: &str) -> GameSettingsCatalog {
    let normalized = match game_id {
        "valorant" | "cs2" | "fortnite" | "apex" | "r6" => game_id,
        _ => "valorant",
    };

    let (game_name, short_name, config_format, mut fields, presets) = match normalized {
        "cs2" => cs2_spec(),
        "fortnite" => fortnite_spec(),
        "apex" => apex_spec(),
        "r6" => r6_spec(),
        _ => valorant_spec(),
    };

    let files = discover_config_files(normalized);
    let mut live_map: HashMap<String, String> = HashMap::new();
    if normalized == "valorant" {
        // Merge the newest RiotUserSettings.ini AND newest GameUserSettings.ini
        let newest_riot = files
            .iter()
            .find(|p| p.file_name().and_then(|n| n.to_str()).map(|s| s.eq_ignore_ascii_case("RiotUserSettings.ini")).unwrap_or(false));
        let newest_gus = files
            .iter()
            .find(|p| p.file_name().and_then(|n| n.to_str()).map(|s| s.eq_ignore_ascii_case("GameUserSettings.ini")).unwrap_or(false));
        for target in [newest_gus, newest_riot].into_iter().flatten() {
            if let Ok(content) = fs::read_to_string(target) {
                for (k, v) in parse_ini_values(&content) {
                    live_map.insert(k, v);
                }
            }
        }
    } else if let Some(first) = files.first() {
        if let Ok(content) = fs::read_to_string(first) {
            live_map = if is_kv_game(normalized) {
                parse_kv_values(&content)
            } else {
                parse_ini_values(&content)
            };
        }
    }

    for f in fields.iter_mut() {
        if let Some(v) = live_map.get(&f.key) {
            f.current_value = Some(v.clone());
        }
    }

    let saved = read_saved_presets();
    let has_backup = stock_backup_dir(normalized).is_dir();

    GameSettingsCatalog {
        game_id: normalized.to_string(),
        game_name: game_name.to_string(),
        short_name: short_name.to_string(),
        config_format: config_format.to_string(),
        config_found: !files.is_empty(),
        config_paths: files.iter().map(|p| p.to_string_lossy().to_string()).collect(),
        active_preset_id: saved.get(normalized).cloned(),
        has_backup,
        presets,
        fields,
    }
}

fn backup_file(src: &Path, dir: &Path, idx: usize) {
    let _ = fs::create_dir_all(dir);
    let fname = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.txt");
    let dest = dir.join(format!("{}_{}", idx, fname));
    let _ = fs::copy(src, dest);
}

fn val_preset_rgba(idx: u8) -> (u8, u8, u8, u8) {
    match idx {
        1 => (0, 255, 0, 255),       // Green
        2 => (127, 255, 0, 255),     // Yellow Green
        3 => (210, 255, 0, 255),     // Green Yellow
        4 => (255, 255, 0, 255),     // Yellow
        5 => (0, 255, 255, 255),     // Cyan
        6 => (255, 0, 255, 255),     // Pink
        7 => (255, 0, 0, 255),       // Red
        _ => (255, 255, 255, 255),   // White
    }
}

fn parse_hex_rgba(hex: &str) -> Option<(u8, u8, u8, u8)> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() < 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    let a = if h.len() >= 8 {
        u8::from_str_radix(&h[6..8], 16).unwrap_or(255)
    } else {
        255
    };
    Some((r, g, b, a))
}

/// Parses a VALORANT `0;P;...` crosshair share code into Riot's exact SavedCrosshairProfileData JSON object.
fn build_valorant_crosshair_profile(code: &str, display_name: &str) -> Option<serde_json::Value> {
    let trimmed = code.trim();
    if !trimmed.starts_with("0;") {
        return None;
    }
    let tokens: Vec<&str> = trimmed.split(';').collect();

    let mut color = val_preset_rgba(0);
    let mut color_custom = (255u8, 255u8, 255u8, 255u8);
    let mut use_custom = false;
    let mut has_outline = true;
    let mut outline_thick: f64 = 1.0;
    let mut outline_opacity: f64 = 0.5;
    let mut show_dot = false;
    let mut dot_size: f64 = 2.0;
    let mut dot_opacity: f64 = 1.0;
    let mut fade_firing = true;
    let mut show_spec = true;

    let mut in_show = true;
    let mut in_thick: f64 = 2.0;
    let mut in_len: f64 = 6.0;
    let mut in_len_v: Option<f64> = None;
    let mut in_off: f64 = 3.0;
    let mut in_op: f64 = 0.8;
    let mut in_mov = false;
    let mut in_fire = true;

    let mut out_show = true;
    let mut out_thick: f64 = 2.0;
    let mut out_len: f64 = 2.0;
    let mut out_len_v: Option<f64> = None;
    let mut out_off: f64 = 10.0;
    let mut out_op: f64 = 0.35;
    let mut out_mov = true;
    let mut out_fire = true;

    let mut sniper_color = (255u8, 0u8, 0u8, 255u8);
    let mut sniper_custom = (255u8, 255u8, 255u8, 255u8);
    let mut sniper_use_custom = false;
    let mut sniper_size: f64 = 1.0;
    let mut sniper_op: f64 = 0.75;
    let mut sniper_show = true;

    let mut section = "G";
    let mut i = 1usize;
    while i < tokens.len() {
        let tok = tokens[i];
        if matches!(tok, "P" | "A" | "S") {
            section = tok;
            i += 1;
            continue;
        }
        if i + 1 >= tokens.len() {
            break;
        }
        let val = tokens[i + 1];
        match section {
            "P" => match tok {
                "c" => {
                    if let Ok(n) = val.parse::<u8>() {
                        if n == 8 {
                            use_custom = true;
                        } else {
                            color = val_preset_rgba(n);
                        }
                    }
                }
                "u" => {
                    if let Some(rgba) = parse_hex_rgba(val) {
                        color_custom = rgba;
                        use_custom = true;
                    }
                }
                "h" => has_outline = val != "0",
                "t" => { if let Ok(v) = val.parse::<f64>() { outline_thick = v; } }
                "o" => { if let Ok(v) = val.parse::<f64>() { outline_opacity = v; } }
                "d" => show_dot = val == "1",
                "z" => { if let Ok(v) = val.parse::<f64>() { dot_size = v; } }
                "a" => { if let Ok(v) = val.parse::<f64>() { dot_opacity = v; } }
                "f" => fade_firing = val != "0",
                "s" => show_spec = val != "0",
                "0b" => in_show = val != "0",
                "0t" => { if let Ok(v) = val.parse::<f64>() { in_thick = v; } }
                "0l" => { if let Ok(v) = val.parse::<f64>() { in_len = v; } }
                "0v" => { if let Ok(v) = val.parse::<f64>() { in_len_v = Some(v); } }
                "0o" => { if let Ok(v) = val.parse::<f64>() { in_off = v; } }
                "0a" => { if let Ok(v) = val.parse::<f64>() { in_op = v; } }
                "0m" => in_mov = val == "1",
                "0f" => in_fire = val != "0",
                "1b" => out_show = val != "0",
                "1t" => { if let Ok(v) = val.parse::<f64>() { out_thick = v; } }
                "1l" => { if let Ok(v) = val.parse::<f64>() { out_len = v; } }
                "1v" => { if let Ok(v) = val.parse::<f64>() { out_len_v = Some(v); } }
                "1o" => { if let Ok(v) = val.parse::<f64>() { out_off = v; } }
                "1a" => { if let Ok(v) = val.parse::<f64>() { out_op = v; } }
                "1m" => out_mov = val == "1",
                "1f" => out_fire = val != "0",
                _ => {}
            },
            "S" => match tok {
                "c" => {
                    if let Ok(n) = val.parse::<u8>() {
                        if n == 8 { sniper_use_custom = true; } else { sniper_color = val_preset_rgba(n); }
                    }
                }
                "t" => {
                    if let Some(rgba) = parse_hex_rgba(val) {
                        sniper_custom = rgba;
                        sniper_use_custom = true;
                    }
                }
                "s" => { if let Ok(v) = val.parse::<f64>() { sniper_size = v; } }
                "o" => { if let Ok(v) = val.parse::<f64>() { sniper_op = v; } }
                "d" => sniper_show = val != "0",
                _ => {}
            },
            _ => {}
        }
        i += 2;
    }

    let in_v = in_len_v.unwrap_or(in_len);
    let out_v = out_len_v.unwrap_or(out_len);
    let primary = serde_json::json!({
        "color": { "b": color.2, "g": color.1, "r": color.0, "a": color.3 },
        "colorCustom": { "b": color_custom.2, "g": color_custom.1, "r": color_custom.0, "a": color_custom.3 },
        "bUseCustomColor": use_custom,
        "bHasOutline": has_outline,
        "outlineThickness": outline_thick,
        "outlineColor": { "b": 0, "g": 0, "r": 0, "a": 255 },
        "outlineOpacity": outline_opacity,
        "centerDotSize": dot_size,
        "centerDotOpacity": dot_opacity,
        "bDisplayCenterDot": show_dot,
        "bFadeCrosshairWithFiringError": fade_firing,
        "bShowSpectatedPlayerCrosshair": show_spec,
        "bHideCrosshair": false,
        "bFixMinErrorAcrossWeapons": false,
        "innerLines": {
            "lineThickness": in_thick,
            "lineLength": in_len,
            "lineLengthVertical": in_v,
            "lineOffset": in_off,
            "bAllowVertScaling": in_len_v.is_some(),
            "bShowMovementError": in_mov,
            "bShowShootingError": in_fire,
            "bShowMinError": false,
            "opacity": in_op,
            "bShowLines": in_show,
            "firingErrorScale": 1,
            "movementErrorScale": 1
        },
        "outerLines": {
            "lineThickness": out_thick,
            "lineLength": out_len,
            "lineLengthVertical": out_v,
            "lineOffset": out_off,
            "bAllowVertScaling": out_len_v.is_some(),
            "bShowMovementError": out_mov,
            "bShowShootingError": out_fire,
            "bShowMinError": false,
            "opacity": out_op,
            "bShowLines": out_show,
            "firingErrorScale": 1,
            "movementErrorScale": 1
        }
    });

    Some(serde_json::json!({
        "primary": primary,
        "aDS": primary,
        "focusMode": primary,
        "sniper": {
            "centerDotColor": { "b": sniper_color.2, "g": sniper_color.1, "r": sniper_color.0, "a": sniper_color.3 },
            "centerDotColorCustom": { "b": sniper_custom.2, "g": sniper_custom.1, "r": sniper_custom.0, "a": sniper_custom.3 },
            "centerDotSize": sniper_size,
            "centerDotOpacity": sniper_op,
            "bDisplayCenterDot": sniper_show,
            "bUseCustomCenterDotColor": sniper_use_custom
        },
        "bUsePrimaryCrosshairForADS": true,
        "bUsePrimaryCrosshairForFocusMode": true,
        "bUseCustomCrosshairOnAllPrimary": false,
        "bUseAdvancedOptions": false,
        "bScaleToResolution": false,
        "profileName": display_name
    }))
}

/// Injects a parsed VALORANT crosshair profile into `EAresStringSettingName::SavedCrosshairProfileData`
/// inside `RiotUserSettings.ini` and selects it as `currentProfile` without deleting user crosshairs.
fn build_valorant_crosshair_ini_updates(
    original_ini: &str,
    code: &str,
    pro_name: &str,
) -> Vec<(String, String, String)> {
    let label = format!("BareFrame - {}", pro_name);
    let Some(new_profile) = build_valorant_crosshair_profile(code, &label) else {
        return Vec::new();
    };

    let existing_line = original_ini
        .lines()
        .find(|l| l.trim_start().starts_with("EAresStringSettingName::SavedCrosshairProfileData="));

    let mut root: serde_json::Value = existing_line
        .and_then(|line| line.split_once('=').map(|(_, v)| v.trim()))
        .map(|raw| raw.trim_matches('"').replace("\\\"", "\""))
        .and_then(|unescaped| serde_json::from_str::<serde_json::Value>(&unescaped).ok())
        .unwrap_or_else(|| serde_json::json!({ "currentProfile": 0, "profiles": [] }));

    let profiles = root
        .as_object_mut()
        .and_then(|o| o.get_mut("profiles"))
        .and_then(|v| v.as_array_mut());

    let Some(profiles_arr) = profiles else {
        return Vec::new();
    };

    // Reuse an existing "BareFrame - ..." slot if present (or replace last slot if at 10-profile cap)
    let target_idx = if let Some(pos) = profiles_arr.iter().position(|p| {
        p.get("profileName")
            .and_then(|n| n.as_str())
            .map(|s| s.starts_with("BareFrame - "))
            .unwrap_or(false)
    }) {
        profiles_arr[pos] = new_profile;
        pos
    } else if profiles_arr.len() >= 10 {
        let last = profiles_arr.len() - 1;
        profiles_arr[last] = new_profile;
        last
    } else {
        profiles_arr.push(new_profile);
        profiles_arr.len() - 1
    };

    if let Some(obj) = root.as_object_mut() {
        obj.insert("currentProfile".into(), serde_json::json!(target_idx));
    }

    let Ok(serialized) = serde_json::to_string(&root) else {
        return Vec::new();
    };
    let escaped = format!("\"{}\"", serialized.replace('"', "\\\""));

    vec![
        (
            "Settings".into(),
            "EAresStringSettingName::SavedCrosshairProfileData".into(),
            escaped,
        ),
        (
            "Settings".into(),
            "EAresStringSettingName::CrosshairProfileName".into(),
            label,
        ),
    ]
}

pub fn apply_game_settings(input: ApplyGameSettingsInput) -> Result<ApplyGameSettingsResponse, String> {
    let game_id = match input.game_id.as_str() {
        "valorant" | "cs2" | "fortnite" | "apex" | "r6" => input.game_id.as_str(),
        _ => return Err("Select a specific game profile (VALORANT, CS2, Fortnite, Apex, or R6 Siege).".into()),
    };

    let catalog = get_game_settings_catalog(game_id);
    let files = discover_config_files(game_id);
    if files.is_empty() {
        return Err(format!(
            "No local {} config file found yet. Launch {} once so it generates its settings file, then click Refresh.",
            catalog.short_name, catalog.game_name
        ));
    }

    let stock_dir = stock_backup_dir(game_id);

    // Restore original pre-BareFrame backup if requested and available
    if input.restore_backup.unwrap_or(false) && stock_dir.is_dir() {
        let mut restored = 0usize;
        for (idx, target) in files.iter().enumerate() {
            let fname = target
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("config.txt");
            let candidate = stock_dir.join(format!("{}_{}", idx, fname));
            if candidate.is_file() && fs::copy(&candidate, target).is_ok() {
                restored += 1;
            }
        }
        if restored > 0 {
            write_saved_preset(game_id, "stock");
            return Ok(ApplyGameSettingsResponse {
                game_id: game_id.to_string(),
                applied_count: catalog.fields.len(),
                files_updated: restored,
                backup_dir: stock_dir.to_string_lossy().to_string(),
                active_preset_id: "stock".into(),
                message: format!(
                    "Restored original pre-BareFrame {} config backup ({} file{}).",
                    catalog.short_name,
                    restored,
                    if restored == 1 { "" } else { "s" }
                ),
            });
        }
    }

    if game_id == "valorant" && is_valorant_running() {
        return Err("VALORANT is currently running. Close VALORANT first so Riot doesn't overwrite your new settings on exit.".into());
    }

    // Validate submitted keys against the game's allowed field catalog
    let mut allowed: HashMap<&str, &GameSettingField> = HashMap::new();
    for f in &catalog.fields {
        allowed.insert(f.key.as_str(), f);
    }

    let mut clean_updates: Vec<(String, String, String)> = Vec::new();
    for (k, v) in &input.values {
        if let Some(field) = allowed.get(k.as_str()) {
            let valid_opt = field.options.iter().any(|o| o.value == *v);
            if valid_opt {
                clean_updates.push((field.section.clone(), field.key.clone(), v.clone()));
            }
        }
    }

    if clean_updates.is_empty() {
        return Err("No valid settings were selected to apply.".into());
    }

    // Save first-time stock backup (per-file so newly supported files like RiotUserSettings.ini are always backed up) + timestamped snapshot
    let _ = fs::create_dir_all(&stock_dir);
    for (idx, f) in files.iter().enumerate() {
        let fname = f.file_name().and_then(|n| n.to_str()).unwrap_or("config.txt");
        let dest = stock_dir.join(format!("{}_{}", idx, fname));
        if !dest.is_file() {
            let _ = fs::copy(f, dest);
        }
    }
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let snap_dir = backup_root().join(format!("game-settings-{}-{}", game_id, stamp));
    for (idx, f) in files.iter().enumerate() {
        backup_file(f, &snap_dir, idx);
    }

    let mut files_updated = 0usize;
    let kv_mode = is_kv_game(game_id);
    for target in &files {
        let original = fs::read_to_string(target).unwrap_or_default();
        let patched = if kv_mode {
            let kv_pairs: Vec<(String, String)> = clean_updates
                .iter()
                .map(|(_, k, v)| (k.clone(), v.clone()))
                .collect();
            patch_kv_content(&original, &kv_pairs)
        } else if game_id == "valorant" {
            let is_riot_ini = target
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.eq_ignore_ascii_case("RiotUserSettings.ini"))
                .unwrap_or(false);
            if is_riot_ini {
                // Only write local graphics/perf Settings keys; roaming keys like SavedCrosshairProfileData
                // are overwritten by Riot's cloud sync on login, so crosshairs are copied to clipboard instead.
                let riot_updates: Vec<(String, String, String)> = clean_updates
                    .iter()
                    .filter(|(sec, _, _)| sec.eq_ignore_ascii_case("Settings"))
                    .cloned()
                    .collect();
                if riot_updates.is_empty() {
                    continue;
                }
                patch_ini_content(&original, &riot_updates)
            } else {
                let mut gus_updates: Vec<(String, String, String)> = clean_updates
                    .iter()
                    .filter(|(sec, _, _)| !sec.eq_ignore_ascii_case("Settings"))
                    .cloned()
                    .collect();
                // Keep LastConfirmedFullscreenMode & FullscreenMode in sync with PreferredFullscreenMode
                if let Some((_, _, mode_val)) = gus_updates
                    .iter()
                    .find(|(_, k, _)| k == "PreferredFullscreenMode")
                    .cloned()
                {
                    gus_updates.push((
                        "/Script/ShooterGame.ShooterGameUserSettings".into(),
                        "LastConfirmedFullscreenMode".into(),
                        mode_val.clone(),
                    ));
                    gus_updates.push((
                        "/Script/ShooterGame.ShooterGameUserSettings".into(),
                        "FullscreenMode".into(),
                        mode_val,
                    ));
                }
                if gus_updates.is_empty() {
                    continue;
                }
                patch_ini_content(&original, &gus_updates)
            }
        } else {
            patch_ini_content(&original, &clean_updates)
        };
        fs::write(target, patched).map_err(|e| format!("Failed writing {}: {}", target.display(), e))?;
        files_updated += 1;
    }

    let active_preset_id = input.preset_id.unwrap_or_else(|| "custom".into());
    write_saved_preset(game_id, &active_preset_id);

    Ok(ApplyGameSettingsResponse {
        game_id: game_id.to_string(),
        applied_count: clean_updates.len(),
        files_updated,
        backup_dir: snap_dir.to_string_lossy().to_string(),
        active_preset_id,
        message: format!(
            "Applied {} {} settings across {} config file{} (backup saved).",
            clean_updates.len(),
            catalog.short_name,
            files_updated,
            if files_updated == 1 { "" } else { "s" }
        ),
    })
}

/// Applies the user's Target FPS directly as a clean in-game framerate cap without touching other settings.
pub fn apply_game_fps_cap(game_id: &str, target_fps: u32) -> Result<ApplyGameSettingsResponse, String> {
    let clamped = target_fps.clamp(60, 720);
    let target_game = if game_id == "all" { "valorant" } else { game_id };
    let files = discover_config_files(target_game);
    if files.is_empty() {
        return Err(format!("No local config files found for {}. Launch the game once first.", target_game));
    }
    if target_game == "valorant" && is_valorant_running() {
        return Err("VALORANT is currently running. Close VALORANT first so Riot doesn't overwrite your FPS cap on exit.".into());
    }

    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let snap_dir = backup_root().join(format!("game-fpscap-{}-{}", target_game, stamp));
    for (idx, f) in files.iter().enumerate() {
        backup_file(f, &snap_dir, idx);
    }

    let mut files_updated = 0usize;
    for target in &files {
        let original = fs::read_to_string(target).unwrap_or_default();
        let fname = target.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let patched = match target_game {
            "valorant" => {
                if fname.eq_ignore_ascii_case("RiotUserSettings.ini") {
                    let updates = vec![
                        ("Settings".into(), "EAresBoolSettingName::LimitFramerateAlways".into(), "True".into()),
                        ("Settings".into(), "EAresFloatSettingName::MaxFramerateAlways".into(), clamped.to_string()),
                    ];
                    patch_ini_content(&original, &updates)
                } else {
                    let updates = vec![(
                        "/Script/ShooterGame.ShooterGameUserSettings".into(),
                        "FrameRateLimit".into(),
                        format!("{}.000000", clamped),
                    )];
                    patch_ini_content(&original, &updates)
                }
            }
            "fortnite" => {
                let updates = vec![(
                    "/Script/FortniteGame.FortGameUserSettings".into(),
                    "FrameRateLimit".into(),
                    format!("{}.000000", clamped),
                )];
                patch_ini_content(&original, &updates)
            }
            "r6" => {
                let updates = vec![("DISPLAY_SETTINGS".into(), "FPSLimit".into(), clamped.to_string())];
                patch_ini_content(&original, &updates)
            }
            _ => {
                return Err(format!("In-game FPS cap sync is currently supported for VALORANT, Fortnite, and R6 Siege (not {}).", target_game));
            }
        };
        fs::write(target, patched).map_err(|e| format!("Failed writing {}: {}", target.display(), e))?;
        files_updated += 1;
    }

    Ok(ApplyGameSettingsResponse {
        game_id: target_game.to_string(),
        applied_count: 1,
        files_updated,
        backup_dir: snap_dir.to_string_lossy().to_string(),
        active_preset_id: format!("fps-cap-{}", clamped),
        message: format!(
            "Locked {} in-game FPS cap to {} FPS across {} file{}.",
            target_game.to_uppercase(),
            clamped,
            files_updated,
            if files_updated == 1 { "" } else { "s" }
        ),
    })
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ValorantCloudSnapshot {
    pub found: bool,
    pub enemy_highlight: String,
    pub color_blind_mode: i32,
    pub minimap_rotates: bool,
    pub minimap_centered: bool,
    pub show_bullet_tracers: bool,
    pub show_blood: bool,
    pub mouse_sensitivity: Option<f64>,
    pub crosshair_profile_name: Option<String>,
}

/// Read-only scan of the active VALORANT account's RiotUserSettings.ini cloud-synced fields
/// for the Smart Diff checklist (never modifies cloud keys or calls Riot APIs).
pub fn read_valorant_cloud_snapshot() -> ValorantCloudSnapshot {
    let files = discover_config_files("valorant");
    let riot_ini = files.into_iter().find(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.eq_ignore_ascii_case("RiotUserSettings.ini"))
            .unwrap_or(false)
    });
    let Some(path) = riot_ini else {
        return ValorantCloudSnapshot {
            found: false,
            enemy_highlight: "Unknown".into(),
            color_blind_mode: -1,
            minimap_rotates: true,
            minimap_centered: true,
            show_bullet_tracers: true,
            show_blood: true,
            mouse_sensitivity: None,
            crosshair_profile_name: None,
        };
    };
    let text = fs::read_to_string(&path).unwrap_or_default();
    let vals = parse_ini_values(&text);
    let cb: i32 = vals
        .get("EAresIntSettingName::ColorBlindMode")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let enemy_highlight = match cb {
        1 => "Purple (Protanopia)".into(),
        2 => "Yellow (Deuteranopia)".into(),
        3 => "Yellow (Tritanopia)".into(),
        _ => "Red (Default)".into(),
    };
    let parse_bool = |k: &str, def: bool| -> bool {
        vals.get(k)
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(def)
    };
    ValorantCloudSnapshot {
        found: true,
        enemy_highlight,
        color_blind_mode: cb,
        minimap_rotates: parse_bool("EAresBoolSettingName::MinimapRotates", true),
        minimap_centered: parse_bool("EAresBoolSettingName::MinimapTranslates", true),
        show_bullet_tracers: parse_bool("EAresBoolSettingName::ShowBulletTracers", true),
        show_blood: parse_bool("EAresBoolSettingName::ShowBlood", true),
        mouse_sensitivity: vals
            .get("EAresFloatSettingName::MouseSensitivity")
            .and_then(|v| v.parse::<f64>().ok()),
        crosshair_profile_name: vals
            .get("EAresStringSettingName::CrosshairProfileName")
            .cloned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pro_valorant_crosshair_codes() {
        let mada = build_valorant_crosshair_profile(
            "0;s;1;P;u;000000FF;o;1;d;1;f;0;m;1;0l;2;0v;3;0o;0;0a;1;0f;0;1b;0;S;b;1;c;8;t;00FF66FF;o;1",
            "BareFrame - mada",
        )
        .expect("mada crosshair should parse");

        assert_eq!(mada["profileName"], "BareFrame - mada");
        assert_eq!(mada["primary"]["bUseCustomColor"], true);
        assert_eq!(mada["primary"]["colorCustom"]["r"], 0);
        assert_eq!(mada["primary"]["bDisplayCenterDot"], true);
        assert_eq!(mada["primary"]["innerLines"]["lineLength"], 2.0);
        assert_eq!(mada["primary"]["innerLines"]["lineLengthVertical"], 3.0);
        assert_eq!(mada["primary"]["innerLines"]["bAllowVertScaling"], true);
        assert_eq!(mada["primary"]["outerLines"]["bShowLines"], false);
        assert_eq!(mada["sniper"]["centerDotColorCustom"]["g"], 255);
    }

    #[test]
    fn injects_and_reuses_bareframe_crosshair_slot_preserving_user_profiles() {
        let sample_ini = concat!(
            "[Settings]\r\n",
            "EAresIntSettingName::MaterialQuality=2\r\n",
            "EAresStringSettingName::CrosshairProfileName=MyMain\r\n",
            "EAresStringSettingName::SavedCrosshairProfileData=\"{\\\"currentProfile\\\":0,\\\"profiles\\\":[{\\\"profileName\\\":\\\"MyMain\\\"}]}\"\r\n",
        );

        let updates1 = build_valorant_crosshair_ini_updates(
            sample_ini,
            "0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0",
            "OXY",
        );
        assert_eq!(updates1.len(), 2);
        let patched1 = patch_ini_content(sample_ini, &updates1);
        assert!(patched1.contains("EAresStringSettingName::CrosshairProfileName=BareFrame - OXY"));
        assert!(patched1.contains("MyMain"));
        assert!(patched1.contains("BareFrame - OXY"));

        // Second apply reuses the BareFrame slot instead of duplicating
        let updates2 = build_valorant_crosshair_ini_updates(
            &patched1,
            "0;P;c;4;h;1;d;0;0b;0;0t;2;0l;2;0o;1;0a;1;0f;0;1b;0;1l;0;1a;0",
            "TenZ",
        );
        let patched2 = patch_ini_content(&patched1, &updates2);
        assert!(patched2.contains("BareFrame - TenZ"));
        assert!(!patched2.contains("BareFrame - OXY"));
        assert!(patched2.contains("MyMain"));
    }
}
