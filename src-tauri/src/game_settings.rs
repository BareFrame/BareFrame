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

/// Discovers real local config files for the requested competitive title.
pub fn discover_config_files(game_id: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    match game_id {
        "valorant" => {
            let root = local_appdata().join("VALORANT").join("Saved").join("Config");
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
            // Sort newest modified first so catalog reads the user's active account
            found.sort_by(|a, b| {
                let ma = fs::metadata(a).and_then(|m| m.modified()).ok();
                let mb = fs::metadata(b).and_then(|m| m.modified()).ok();
                mb.cmp(&ma)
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
    ];

    let presets = vec![
        GameSettingsPreset {
            id: "pro".into(),
            name: "Competitive Pro".into(),
            tag: "Max FPS".into(),
            badge_class: "pill-red".into(),
            summary: "Fullscreen, V-Sync Off, Reflex On + Boost, and all RiotUserSettings.ini graphics set to Low.".into(),
            values: map_of(&[
                ("PreferredFullscreenMode", "0"), ("bUseVSync", "False"),
                ("EAresIntSettingName::NvidiaReflexLowLatencySetting", "2"),
                ("EAresIntSettingName::MaterialQuality", "0"), ("EAresIntSettingName::TextureQuality", "0"),
                ("EAresIntSettingName::DetailQuality", "0"), ("EAresIntSettingName::UIQuality", "0"),
                ("EAresIntSettingName::AntiAliasing", "0"), ("EAresIntSettingName::AnisotropicFiltering", "1"),
                ("EAresBoolSettingName::VignetteEnabled", "False"), ("EAresBoolSettingName::ImproveClarity", "False"),
                ("EAresIntSettingName::BloomQuality", "0"), ("EAresBoolSettingName::DisableDistortion", "True"),
                ("EAresBoolSettingName::ShadowsEnabled", "False"),
            ]),
        },
        GameSettingsPreset {
            id: "balanced".into(),
            name: "Balanced Esports".into(),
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
            ]),
        },
        GameSettingsPreset {
            id: "visibility".into(),
            name: "High Clarity".into(),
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
            ]),
        },
        GameSettingsPreset {
            id: "stock".into(),
            name: "Stock / Backup".into(),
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
            name: "Competitive Pro".into(),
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
            name: "Max Raw FPS".into(),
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
            name: "High Clarity".into(),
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
            name: "Stock / Backup".into(),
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
            name: "FNCS Performance".into(),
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
            name: "DX12 Competitive".into(),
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
            name: "DX12 High Clarity".into(),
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
            name: "Stock / Backup".into(),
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
            name: "ALGS Competitive".into(),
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
            name: "Balanced Esports".into(),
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
            name: "High Clarity".into(),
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
            name: "Stock / Backup".into(),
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
            name: "Pro League Meta".into(),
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
            name: "Max Raw FPS".into(),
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
            name: "High Clarity".into(),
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
            name: "Stock / Backup".into(),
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
                // Keep LastConfirmedFullscreenMode in sync with PreferredFullscreenMode
                if let Some((_, _, mode_val)) = gus_updates
                    .iter()
                    .find(|(_, k, _)| k == "PreferredFullscreenMode")
                    .cloned()
                {
                    gus_updates.push((
                        "/Script/ShooterGame.ShooterGameUserSettings".into(),
                        "LastConfirmedFullscreenMode".into(),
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
