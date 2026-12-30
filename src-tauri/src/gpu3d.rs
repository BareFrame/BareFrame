use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use winreg::enums::*;
use winreg::RegKey;
use crate::games::get_game_profile;
use crate::util::{backup_root, bareframe_local_dir, run_cmd};

// Official NVIDIA DRS Setting IDs (verified directly against nvapi64.dll)
const NV_POWER_MODE: u32 = 0x1057_EB71;
const NV_LOW_LATENCY_ULL: u32 = 0x0005_F543;
const NV_MAX_PRERENDER: u32 = 0x007B_A09E;
const NV_VSYNC: u32 = 0x00A8_79CF;
const NV_TEX_QUALITY: u32 = 0x00CE_2691;
const NV_TRILINEAR_OPT: u32 = 0x002E_CAF2;
const NV_ANISO_SAMPLE_OPT: u32 = 0x00E7_3211;
const NV_NEG_LOD_BIAS: u32 = 0x0019_BB68;
const NV_ANISO_MODE: u32 = 0x10D2_BB16;
const NV_ANISO_LEVEL: u32 = 0x101E_61A9;
const NV_AA_MODE: u32 = 0x107E_FC5B;
const NV_AA_GAMMA: u32 = 0x107D_639D;
const NV_AA_TRANSPARENCY: u32 = 0x10D4_8A85;
const NV_FXAA: u32 = 0x1074_C972;
const NV_AMBIENT_OCCLUSION: u32 = 0x0066_7329;
const NV_THREADED_OPT: u32 = 0x20C1_221E;
const NV_PREF_REFRESH: u32 = 0x0064_B541;
const NV_TRIPLE_BUFFER: u32 = 0x20FD_D1F9;
const NV_SHADER_CACHE_SIZE: u32 = 0x00AC_8497;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SavedVendorState {
    pub preset_id: String,
    pub game_id: String,
    pub game_short_name: String,
    pub target_label: String,
    pub snapshot: HashMap<String, String>,
    pub applied_at: String,
}

fn state_file_path() -> std::path::PathBuf {
    bareframe_local_dir().join("gpu3d-state.json")
}

fn read_saved_state() -> HashMap<String, SavedVendorState> {
    let p = state_file_path();
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_saved_state(map: &HashMap<String, SavedVendorState>) {
    let p = state_file_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(map) {
        let _ = fs::write(p, json);
    }
}

#[derive(Clone, Debug)]
pub struct RawSetting {
    pub key: &'static str,
    pub label: &'static str,
    pub value: String,
    pub nv_id: u32,
    pub nv_val: u32,
    pub nv_extra: Option<(u32, u32)>,
    pub reg_key: &'static str,
    pub reg_str: &'static str,
    pub reg_dword: u32,
    pub reg_kind: &'static str, // "String" | "HexByte" | "RootDWord" | "IntelDWord"
    pub extra_reg: Option<(&'static str, &'static str)>,
    pub game_tuned: bool,
    pub game_reason: String,
}

fn nv_row(
    key: &'static str,
    label: &'static str,
    value: &str,
    nv_id: u32,
    nv_val: u32,
    nv_extra: Option<(u32, u32)>,
) -> RawSetting {
    RawSetting {
        key,
        label,
        value: value.to_string(),
        nv_id,
        nv_val,
        nv_extra,
        reg_key: "",
        reg_str: "",
        reg_dword: 0,
        reg_kind: "",
        extra_reg: None,
        game_tuned: false,
        game_reason: String::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn amd_row(
    key: &'static str,
    label: &'static str,
    value: &str,
    reg_key: &'static str,
    reg_str: &'static str,
    reg_dword: u32,
    reg_kind: &'static str,
    extra_reg: Option<(&'static str, &'static str)>,
) -> RawSetting {
    RawSetting {
        key,
        label,
        value: value.to_string(),
        nv_id: 0,
        nv_val: 0,
        nv_extra: None,
        reg_key,
        reg_str,
        reg_dword,
        reg_kind,
        extra_reg,
        game_tuned: false,
        game_reason: String::new(),
    }
}

fn intel_row(key: &'static str, label: &'static str, value: &str, reg_key: &'static str, reg_dword: u32) -> RawSetting {
    RawSetting {
        key,
        label,
        value: value.to_string(),
        nv_id: 0,
        nv_val: 0,
        nv_extra: None,
        reg_key,
        reg_str: "",
        reg_dword,
        reg_kind: "IntelDWord",
        extra_reg: None,
        game_tuned: false,
        game_reason: String::new(),
    }
}

pub fn resolve_preset_settings(vendor: &str, preset_id: &str, game_id: &str) -> Vec<RawSetting> {
    let v = match vendor {
        "amd" | "intel" => vendor,
        _ => "nvidia",
    };

    let mut rows = match (v, preset_id) {
        ("nvidia", "ultra_low") => vec![
            nv_row("low_latency", "Low Latency Mode", "Ultra", NV_LOW_LATENCY_ULL, 2, None),
            nv_row("prerender", "Max pre-rendered frames", "1", NV_MAX_PRERENDER, 1, None),
            nv_row("power", "Power management mode", "Prefer maximum performance", NV_POWER_MODE, 1, None),
            nv_row("tex_quality", "Texture filtering - Quality", "High performance", NV_TEX_QUALITY, 0x14, None),
            nv_row("trilinear", "Texture filtering - Trilinear optimization", "On", NV_TRILINEAR_OPT, 0, None),
            nv_row("aniso_opt", "Texture filtering - Anisotropic sample opt.", "On", NV_ANISO_SAMPLE_OPT, 1, None),
            nv_row("neg_lod", "Texture filtering - Negative LOD bias", "Allow", NV_NEG_LOD_BIAS, 0, None),
            nv_row("aniso", "Anisotropic filtering", "Off", NV_ANISO_MODE, 1, Some((NV_ANISO_LEVEL, 1))),
            nv_row("aa_mode", "Antialiasing - Mode & FXAA", "Off", NV_AA_MODE, 1, Some((NV_FXAA, 0))),
            nv_row("aa_gamma", "Antialiasing - Gamma & Transparency", "Off", NV_AA_GAMMA, 0, Some((NV_AA_TRANSPARENCY, 0))),
            nv_row("ao", "Ambient Occlusion", "Off", NV_AMBIENT_OCCLUSION, 0, None),
            nv_row("vsync", "Vertical sync & Triple buffering", "Off", NV_VSYNC, 0x0841_6747, Some((NV_TRIPLE_BUFFER, 0))),
            nv_row("threaded", "Threaded optimization", "Auto", NV_THREADED_OPT, 0, None),
            nv_row("refresh", "Preferred refresh rate", "Highest available", NV_PREF_REFRESH, 1, None),
            nv_row("shader_cache", "Shader Cache Size", "Unlimited", NV_SHADER_CACHE_SIZE, 0xFFFF_FFFF, None),
        ],
        ("nvidia", "low") => vec![
            nv_row("low_latency", "Low Latency Mode", "On", NV_LOW_LATENCY_ULL, 1, None),
            nv_row("prerender", "Max pre-rendered frames", "1", NV_MAX_PRERENDER, 1, None),
            nv_row("power", "Power management mode", "Prefer maximum performance", NV_POWER_MODE, 1, None),
            nv_row("tex_quality", "Texture filtering - Quality", "Performance", NV_TEX_QUALITY, 0x0A, None),
            nv_row("trilinear", "Texture filtering - Trilinear optimization", "On", NV_TRILINEAR_OPT, 0, None),
            nv_row("aniso_opt", "Texture filtering - Anisotropic sample opt.", "On", NV_ANISO_SAMPLE_OPT, 1, None),
            nv_row("neg_lod", "Texture filtering - Negative LOD bias", "Clamp", NV_NEG_LOD_BIAS, 1, None),
            nv_row("aniso", "Anisotropic filtering", "Application-controlled", NV_ANISO_MODE, 0, None),
            nv_row("aa_mode", "Antialiasing - Mode & FXAA", "App-controlled / FXAA Off", NV_AA_MODE, 0, Some((NV_FXAA, 0))),
            nv_row("aa_gamma", "Antialiasing - Gamma & Transparency", "Off", NV_AA_GAMMA, 0, Some((NV_AA_TRANSPARENCY, 0))),
            nv_row("ao", "Ambient Occlusion", "Off", NV_AMBIENT_OCCLUSION, 0, None),
            nv_row("vsync", "Vertical sync & Triple buffering", "Off", NV_VSYNC, 0x0841_6747, Some((NV_TRIPLE_BUFFER, 0))),
            nv_row("threaded", "Threaded optimization", "Auto", NV_THREADED_OPT, 0, None),
            nv_row("refresh", "Preferred refresh rate", "Highest available", NV_PREF_REFRESH, 1, None),
            nv_row("shader_cache", "Shader Cache Size", "10 GB", NV_SHADER_CACHE_SIZE, 0x0000_2800, None),
        ],
        ("nvidia", "native") => vec![
            nv_row("low_latency", "Low Latency Mode", "On", NV_LOW_LATENCY_ULL, 1, None),
            nv_row("power", "Power management mode", "Prefer maximum performance", NV_POWER_MODE, 1, None),
            nv_row("tex_quality", "Texture filtering - Quality", "High quality", NV_TEX_QUALITY, 0xFFFF_FFF6, None),
            nv_row("trilinear", "Texture filtering - Trilinear optimization", "Off (pure trilinear)", NV_TRILINEAR_OPT, 1, None),
            nv_row("aniso_opt", "Texture filtering - Anisotropic sample opt.", "Off (full sampling)", NV_ANISO_SAMPLE_OPT, 0, None),
            nv_row("neg_lod", "Texture filtering - Negative LOD bias", "Clamp", NV_NEG_LOD_BIAS, 1, None),
            nv_row("aniso", "Anisotropic filtering", "16x", NV_ANISO_MODE, 1, Some((NV_ANISO_LEVEL, 16))),
            nv_row("aa_mode", "Antialiasing - Mode & FXAA", "App-controlled / FXAA Off", NV_AA_MODE, 0, Some((NV_FXAA, 0))),
            nv_row("aa_gamma", "Antialiasing - Gamma & Transparency", "On / App-controlled", NV_AA_GAMMA, 1, Some((NV_AA_TRANSPARENCY, 0))),
            nv_row("vsync", "Vertical sync", "Use 3D application setting", NV_VSYNC, 0x6092_5292, None),
            nv_row("threaded", "Threaded optimization", "Auto", NV_THREADED_OPT, 0, None),
            nv_row("refresh", "Preferred refresh rate", "Highest available", NV_PREF_REFRESH, 1, None),
            nv_row("shader_cache", "Shader Cache Size", "Unlimited", NV_SHADER_CACHE_SIZE, 0xFFFF_FFFF, None),
        ],
        ("nvidia", _) => vec![
            nv_row("low_latency", "Low Latency Mode", "Driver default (Off)", NV_LOW_LATENCY_ULL, 0, None),
            nv_row("prerender", "Max pre-rendered frames", "Use 3D application setting", NV_MAX_PRERENDER, 0, None),
            nv_row("power", "Power management mode", "Normal", NV_POWER_MODE, 5, None),
            nv_row("tex_quality", "Texture filtering - Quality", "Quality", NV_TEX_QUALITY, 0, None),
            nv_row("trilinear", "Texture filtering - Trilinear optimization", "On (default)", NV_TRILINEAR_OPT, 0, None),
            nv_row("aniso_opt", "Texture filtering - Anisotropic sample opt.", "Off (default)", NV_ANISO_SAMPLE_OPT, 0, None),
            nv_row("neg_lod", "Texture filtering - Negative LOD bias", "Allow (default)", NV_NEG_LOD_BIAS, 0, None),
            nv_row("aniso", "Anisotropic filtering", "Application-controlled", NV_ANISO_MODE, 0, None),
            nv_row("aa_mode", "Antialiasing - Mode & FXAA", "Application-controlled", NV_AA_MODE, 0, Some((NV_FXAA, 0))),
            nv_row("aa_gamma", "Antialiasing - Gamma & Transparency", "Driver default", NV_AA_GAMMA, 1, Some((NV_AA_TRANSPARENCY, 0))),
            nv_row("ao", "Ambient Occlusion", "Driver default (Off)", NV_AMBIENT_OCCLUSION, 0, None),
            nv_row("vsync", "Vertical sync & Triple buffering", "Use 3D application setting", NV_VSYNC, 0x6092_5292, Some((NV_TRIPLE_BUFFER, 0))),
            nv_row("threaded", "Threaded optimization", "Auto", NV_THREADED_OPT, 0, None),
            nv_row("refresh", "Preferred refresh rate", "Application-controlled", NV_PREF_REFRESH, 0, None),
            nv_row("shader_cache", "Shader Cache Size", "Driver default", NV_SHADER_CACHE_SIZE, 0, None),
        ],

        ("amd", "ultra_low") => vec![
            amd_row("antilag", "Radeon Anti-Lag", "Enabled", "AntiLag_DEF", "1", 0, "String", None),
            amd_row("tfq", "Texture filtering quality", "Performance", "TFQ", "2", 0, "String", None),
            amd_row("surface_opt", "Surface format optimization", "Enabled", "SurfaceFormatReplacements", "1", 0, "String", None),
            amd_row("tessellation", "Tessellation mode", "Override off", "Tessellation_OPTION", "2", 0, "String", Some(("Tessellation", "0"))),
            amd_row("vsync", "Wait for vertical refresh", "Always off", "VSyncControl", "0", 0, "String", None),
            amd_row("flip_queue", "Flip queue size", "1 frame", "FlipQueueSize", "1", 0, "HexByte", None),
            amd_row("aniso", "Anisotropic filtering", "Off (application-controlled)", "AnisoType", "0", 0, "String", None),
            amd_row("shader_cache", "Shader cache", "On", "ShaderCache", "2", 0, "HexByte", None),
            amd_row("ulps", "Ultra Low Power State (ULPS)", "Disabled", "EnableUlps", "", 0, "RootDWord", None),
        ],
        ("amd", "low") => vec![
            amd_row("antilag", "Radeon Anti-Lag", "Enabled", "AntiLag_DEF", "1", 0, "String", None),
            amd_row("tfq", "Texture filtering quality", "Standard", "TFQ", "1", 0, "String", None),
            amd_row("surface_opt", "Surface format optimization", "Enabled", "SurfaceFormatReplacements", "1", 0, "String", None),
            amd_row("tessellation", "Tessellation mode", "AMD optimized", "Tessellation_OPTION", "0", 0, "String", None),
            amd_row("vsync", "Wait for vertical refresh", "Off unless app specifies", "VSyncControl", "1", 0, "String", None),
            amd_row("flip_queue", "Flip queue size", "1 frame", "FlipQueueSize", "1", 0, "HexByte", None),
            amd_row("aniso", "Anisotropic filtering", "Application-controlled", "AnisoType", "0", 0, "String", None),
            amd_row("shader_cache", "Shader cache", "AMD optimized", "ShaderCache", "1", 0, "HexByte", None),
            amd_row("ulps", "Ultra Low Power State (ULPS)", "Disabled", "EnableUlps", "", 0, "RootDWord", None),
        ],
        ("amd", "native") => vec![
            amd_row("antilag", "Radeon Anti-Lag", "Enabled", "AntiLag_DEF", "1", 0, "String", None),
            amd_row("tfq", "Texture filtering quality", "High quality", "TFQ", "0", 0, "String", None),
            amd_row("surface_opt", "Surface format optimization", "Disabled (full precision)", "SurfaceFormatReplacements", "0", 0, "String", None),
            amd_row("tessellation", "Tessellation mode", "Use application settings", "Tessellation_OPTION", "1", 0, "String", None),
            amd_row("vsync", "Wait for vertical refresh", "Use application settings", "VSyncControl", "1", 0, "String", None),
            amd_row("aniso", "Anisotropic filtering", "16x", "AnisoType", "2", 0, "String", Some(("AnisoDegree", "16"))),
            amd_row("shader_cache", "Shader cache", "AMD optimized", "ShaderCache", "1", 0, "HexByte", None),
            amd_row("ulps", "Ultra Low Power State (ULPS)", "Disabled", "EnableUlps", "", 0, "RootDWord", None),
        ],
        ("amd", _) => vec![
            amd_row("antilag", "Radeon Anti-Lag", "Driver default", "AntiLag_DEF", "0", 0, "String", None),
            amd_row("tfq", "Texture filtering quality", "Standard (default)", "TFQ", "1", 0, "String", None),
            amd_row("surface_opt", "Surface format optimization", "Default", "SurfaceFormatReplacements", "1", 0, "String", None),
            amd_row("tessellation", "Tessellation mode", "AMD optimized", "Tessellation_OPTION", "0", 0, "String", None),
            amd_row("vsync", "Wait for vertical refresh", "Off unless app specifies", "VSyncControl", "1", 0, "String", None),
            amd_row("flip_queue", "Flip queue size", "Default (3)", "FlipQueueSize", "3", 0, "HexByte", None),
            amd_row("aniso", "Anisotropic filtering", "Application-controlled", "AnisoType", "0", 0, "String", None),
            amd_row("shader_cache", "Shader cache", "AMD optimized", "ShaderCache", "1", 0, "HexByte", None),
            amd_row("ulps", "Ultra Low Power State (ULPS)", "Default (Enabled)", "EnableUlps", "", 1, "RootDWord", None),
        ],

        ("intel", "ultra_low") => vec![
            intel_row("low_latency", "Low latency mode", "On + Boost", "LowLatencyMode", 2),
            intel_row("tex_quality", "Texture filtering quality", "Performance", "TextureFilteringQuality", 2),
            intel_row("vsync", "Vertical sync", "Always off", "VerticalSync", 0),
            intel_row("aniso", "Anisotropic filtering", "Off", "AnisotropicFiltering", 0),
            intel_row("tessellation", "Adaptive tessellation", "Off", "AdaptiveTessellation", 0),
            intel_row("power_save", "Display power saving", "Off", "PowerConservation", 0),
        ],
        ("intel", "low") => vec![
            intel_row("low_latency", "Low latency mode", "On", "LowLatencyMode", 1),
            intel_row("tex_quality", "Texture filtering quality", "Balanced", "TextureFilteringQuality", 1),
            intel_row("vsync", "Vertical sync", "Application choice", "VerticalSync", 1),
            intel_row("aniso", "Anisotropic filtering", "Application choice", "AnisotropicFiltering", 0),
            intel_row("tessellation", "Adaptive tessellation", "On", "AdaptiveTessellation", 1),
            intel_row("power_save", "Display power saving", "Off", "PowerConservation", 0),
        ],
        ("intel", "native") => vec![
            intel_row("low_latency", "Low latency mode", "On", "LowLatencyMode", 1),
            intel_row("tex_quality", "Texture filtering quality", "Quality", "TextureFilteringQuality", 0),
            intel_row("vsync", "Vertical sync", "Application choice", "VerticalSync", 1),
            intel_row("aniso", "Anisotropic filtering", "16x", "AnisotropicFiltering", 16),
            intel_row("tessellation", "Adaptive tessellation", "Off", "AdaptiveTessellation", 0),
            intel_row("power_save", "Display power saving", "Off", "PowerConservation", 0),
        ],
        _ => vec![
            intel_row("low_latency", "Low latency mode", "Driver default (Off)", "LowLatencyMode", 0),
            intel_row("tex_quality", "Texture filtering quality", "Balanced (default)", "TextureFilteringQuality", 1),
            intel_row("vsync", "Vertical sync", "Application choice", "VerticalSync", 1),
            intel_row("aniso", "Anisotropic filtering", "Application choice", "AnisotropicFiltering", 0),
            intel_row("tessellation", "Adaptive tessellation", "Driver default", "AdaptiveTessellation", 1),
            intel_row("power_save", "Display power saving", "Driver default", "PowerConservation", 1),
        ],
    };

    if preset_id == "stock" || game_id == "all" {
        return rows;
    }

    let profile = get_game_profile(game_id);
    let mut tune = |k: &str, val: &str, nv_val: Option<u32>, reg_str: Option<&'static str>, reg_dword: Option<u32>, reason: &str| {
        if let Some(r) = rows.iter_mut().find(|r| r.key == k) {
            r.value = val.to_string();
            if let Some(nv) = nv_val {
                r.nv_val = nv;
            }
            if let Some(rs) = reg_str {
                r.reg_str = rs;
            }
            if let Some(rd) = reg_dword {
                r.reg_dword = rd;
            }
            r.game_tuned = true;
            r.game_reason = format!("{}: {}", profile.short_name, reason);
        }
    };

    match (v, game_id, preset_id) {
        ("nvidia", "valorant", "ultra_low") | ("nvidia", "valorant", "low") | ("nvidia", "valorant", "native") => {
            tune("threaded", "On", Some(1), None, None, "DX11 UE4 draw-call boost");
        }
        ("nvidia", "cs2", "ultra_low") => {
            tune("low_latency", "On", Some(1), None, None, "Avoids Ultra vs. Source 2 Reflex conflict");
            tune("threaded", "On", Some(1), None, None, "Source 2 frame-pacing boost");
        }
        ("nvidia", "cs2", "low") => {
            tune("threaded", "On", Some(1), None, None, "Source 2 frame-pacing boost");
        }
        ("nvidia", "fortnite", "ultra_low") => {
            tune("low_latency", "On", Some(1), None, None, "UE5 DX12 defers to in-game Reflex");
            tune("threaded", "Auto", Some(0), None, None, "DX12 native multi-threading");
        }
        ("nvidia", "fortnite", "low") => {
            tune("shader_cache", "Unlimited", Some(0xFFFF_FFFF), None, None, "Prevents UE5 shader stutters");
        }
        ("nvidia", "apex", "ultra_low") => {
            tune("low_latency", "On", Some(1), None, None, "Smoother with Apex Reflex/DX12");
            tune("threaded", "On", Some(1), None, None, "Source engine frame-time gain");
        }
        ("nvidia", "apex", "low") => {
            tune("threaded", "On", Some(1), None, None, "Source engine frame-time gain");
        }
        ("amd", "fortnite", "low") => {
            tune("shader_cache", "On", None, Some("2"), None, "Prevents UE5 shader stutters");
        }
        ("amd", "cs2", "low") => {
            tune("tfq", "Performance", None, Some("2"), None, "Higher Source 2 1% lows");
        }
        ("intel", "fortnite", "ultra_low") => {
            tune("low_latency", "On", None, None, Some(1), "Smoother DX12 UE5 frame pacing");
        }
        _ => {}
    }

    rows
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GpuAdapterInfo {
    pub name: String,
    pub pnp: String,
    pub driver_version: String,
    pub vendor: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DetectGpuResponse {
    pub primary: GpuAdapterInfo,
    pub gpus: Vec<GpuAdapterInfo>,
    pub detected_vendor: String,
    pub nvapi_available: bool,
    pub hags_enabled: bool,
    pub saved_state: HashMap<String, SavedVendorState>,
}

fn classify_vendor(pnp: &str, name: &str) -> String {
    let s = format!("{} {}", pnp, name).to_ascii_uppercase();
    if s.contains("VEN_10DE") || s.contains("NVIDIA") || s.contains("GEFORCE") || s.contains("RTX") || s.contains("GTX") {
        "nvidia".into()
    } else if s.contains("VEN_1002") || s.contains("AMD") || s.contains("RADEON") {
        "amd".into()
    } else if s.contains("VEN_8086") || s.contains("INTEL") {
        "intel".into()
    } else {
        "unknown".into()
    }
}

/// Fast native scan of ACTIVE display adapters using Win32 `EnumDisplayDevicesW` first
/// (so uninstalled/stale registry drivers from another GPU never falsely show up!),
/// enriched with driver version from `{4d36e968-e325-11ce-bfc1-08002be10318}`.
pub fn detect_gpu_driver() -> DetectGpuResponse {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE,
    };

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut reg_versions: HashMap<String, (String, String)> = HashMap::new();
    let mut reg_gpus: Vec<GpuAdapterInfo> = Vec::new();

    if let Ok(class_key) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}") {
        for sub in class_key.enum_keys().flatten() {
            if sub.len() == 4 && sub.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(ak) = class_key.open_subkey(&sub) {
                    let name: String = ak.get_value("DriverDesc").unwrap_or_default();
                    let pnp: String = ak.get_value("MatchingDeviceId").unwrap_or_default();
                    let drv: String = ak.get_value("DriverVersion").unwrap_or_default();
                    let lower = name.to_ascii_lowercase();
                    if !name.is_empty()
                        && !lower.contains("basic")
                        && !lower.contains("virtual")
                        && !lower.contains("remote")
                        && !lower.contains("parsec")
                    {
                        reg_versions.insert(lower.clone(), (pnp.clone(), drv.clone()));
                        let vendor = classify_vendor(&pnp, &name);
                        reg_gpus.push(GpuAdapterInfo {
                            name,
                            pnp,
                            driver_version: drv,
                            vendor,
                        });
                    }
                }
            }
        }
    }

    // Enumerate ACTUALLY ACTIVE hardware display adapters on this PC right now
    let mut active_gpus: Vec<GpuAdapterInfo> = Vec::new();
    let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    unsafe {
        let mut idx = 0u32;
        loop {
            let mut dd: DISPLAY_DEVICEW = std::mem::zeroed();
            dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
            if EnumDisplayDevicesW(std::ptr::null(), idx, &mut dd, 0) == 0 {
                break;
            }
            idx += 1;
            if (dd.StateFlags & DISPLAY_DEVICE_ACTIVE) == 0 {
                continue;
            }
            let len = dd.DeviceString.iter().position(|&c| c == 0).unwrap_or(dd.DeviceString.len());
            let name = String::from_utf16_lossy(&dd.DeviceString[..len]).trim().to_string();
            let lower = name.to_ascii_lowercase();
            if name.is_empty()
                || seen_names.contains(&lower)
                || lower.contains("basic")
                || lower.contains("virtual")
                || lower.contains("remote")
                || lower.contains("parsec")
            {
                continue;
            }
            seen_names.insert(lower.clone());
            let (pnp, drv) = reg_versions
                .get(&lower)
                .cloned()
                .unwrap_or_else(|| (String::new(), "Active Driver".into()));
            let vendor = classify_vendor(&pnp, &name);
            active_gpus.push(GpuAdapterInfo {
                name,
                pnp,
                driver_version: drv,
                vendor,
            });
        }
    }

    let gpus = if !active_gpus.is_empty() { active_gpus } else { reg_gpus };

    let primary = gpus
        .iter()
        .find(|g| g.vendor == "nvidia")
        .or_else(|| gpus.iter().find(|g| g.vendor == "amd" && !g.name.ends_with("Radeon(TM) Graphics")))
        .or_else(|| gpus.iter().find(|g| g.vendor == "amd"))
        .or_else(|| gpus.iter().find(|g| g.vendor == "intel"))
        .cloned()
        .unwrap_or(GpuAdapterInfo {
            name: "NVIDIA / Windows Display Adapter".into(),
            pnp: String::new(),
            driver_version: "Unknown".into(),
            vendor: "nvidia".into(),
        });

    let detected_vendor = if primary.vendor == "unknown" {
        "nvidia".to_string()
    } else {
        primary.vendor.clone()
    };

    let nvapi_available = Path::new(r"C:\Windows\System32\nvapi64.dll").exists();
    let hags_enabled = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers")
        .and_then(|k| k.get_value::<u32, _>("HwSchMode"))
        .map(|v| v == 2)
        .unwrap_or(false);

    DetectGpuResponse {
        primary,
        gpus,
        detected_vendor,
        nvapi_available,
        hags_enabled,
        saved_state: read_saved_state(),
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSettingRow {
    pub key: String,
    pub label: String,
    pub value: String,
    pub game_tuned: bool,
    pub game_reason: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPreset {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub badge_class: String,
    pub summary: String,
    pub game_adjusted_count: usize,
    pub settings: Vec<CatalogSettingRow>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Gpu3dCatalog {
    pub vendor: String,
    pub game_id: String,
    pub label: String,
    pub driver_name: String,
    pub presets: Vec<CatalogPreset>,
}

pub fn get_gpu3d_catalog(vendor: &str, game_id: &str) -> Gpu3dCatalog {
    let v = match vendor {
        "amd" | "intel" => vendor,
        _ => "nvidia",
    };
    let (label, driver_name) = match v {
        "amd" => ("AMD Radeon", "AMD Software: Adrenalin — Global Graphics (UMD)"),
        "intel" => ("Intel Arc / Graphics", "Intel Graphics Software — Global 3D Settings"),
        _ => ("NVIDIA GeForce", "NVIDIA Control Panel — Global Settings (NVAPI DRS)"),
    };

    let metas = [
        (
            "ultra_low",
            "Ultra low",
            "Max FPS & lowest latency",
            "pill-red",
            "Applies maximum-FPS, lowest-latency settings globally across your 3D control panel, with engine-specific adjustments for your active game.",
        ),
        (
            "low",
            "Low",
            "Competitive clarity",
            "pill-blue",
            "Keeps low latency and high FPS globally while clamping texture shimmer so distant targets stay sharp.",
        ),
        (
            "stock",
            "Stock",
            "Driver defaults",
            "pill-neutral",
            "Restores official NVIDIA, AMD, or Intel Global 3D factory defaults and clears BareFrame overrides cleanly.",
        ),
        (
            "native",
            "Native",
            "Full fidelity + low lag",
            "pill-opt",
            "Full High Quality filtering and 16x anisotropic clarity globally while keeping low latency and maximum GPU performance clocks.",
        ),
    ];

    let presets = metas
        .into_iter()
        .map(|(id, name, tag, badge_class, summary)| {
            let resolved = resolve_preset_settings(v, id, game_id);
            let game_adjusted_count = resolved.iter().filter(|s| s.game_tuned).count();
            let settings = resolved
                .into_iter()
                .map(|r| CatalogSettingRow {
                    key: r.key.to_string(),
                    label: r.label.to_string(),
                    value: r.value,
                    game_tuned: r.game_tuned,
                    game_reason: r.game_reason,
                })
                .collect();
            CatalogPreset {
                id: id.into(),
                name: name.into(),
                tag: tag.into(),
                badge_class: badge_class.into(),
                summary: summary.into(),
                game_adjusted_count,
                settings,
            }
        })
        .collect();

    Gpu3dCatalog {
        vendor: v.into(),
        game_id: game_id.into(),
        label: label.into(),
        driver_name: driver_name.into(),
        presets,
    }
}

/// Pure Native Rust FFI into `C:\Windows\System32\nvapi64.dll` (~3 ms execution, zero PowerShell!).
fn apply_nvidia_drs_native(preset_id: &str, rows: &[RawSetting], target_exes: &[String]) -> Result<(usize, usize), String> {
    use libloading::{Library, Symbol};

    type QueryInterfaceFn = unsafe extern "C" fn(u32) -> *const ();
    type FnInit = unsafe extern "C" fn() -> i32;
    type FnUnload = unsafe extern "C" fn() -> i32;
    type FnCreateSession = unsafe extern "C" fn(*mut usize) -> i32;
    type FnDestroySession = unsafe extern "C" fn(usize) -> i32;
    type FnLoadSettings = unsafe extern "C" fn(usize) -> i32;
    type FnSaveSettings = unsafe extern "C" fn(usize) -> i32;
    type FnGetBaseProfile = unsafe extern "C" fn(usize, *mut usize) -> i32;
    type FnFindApp = unsafe extern "C" fn(usize, *const u16, *mut usize, *mut u8) -> i32;
    type FnSetSetting = unsafe extern "C" fn(usize, usize, *const u8) -> i32;
    type FnDeleteSetting = unsafe extern "C" fn(usize, usize, u32) -> i32;

    unsafe {
        let lib = Library::new(r"C:\Windows\System32\nvapi64.dll")
            .map_err(|e| format!("Could not load nvapi64.dll: {}", e))?;
        let query: Symbol<QueryInterfaceFn> = lib
            .get(b"nvapi_QueryInterface\0")
            .map_err(|e| format!("Missing nvapi_QueryInterface: {}", e))?;

        macro_rules! nv_fn {
            ($id:expr, $t:ty) => {{
                let id: u32 = $id;
                let ptr = query(id);
                if ptr.is_null() {
                    return Err(format!("Missing NVAPI interface 0x{:08X}", id));
                }
                std::mem::transmute::<*const (), $t>(ptr)
            }};
        }

        let init = nv_fn!(0x0150_E828, FnInit);
        let unload = nv_fn!(0xD22B_DD7E, FnUnload);
        let create_sess = nv_fn!(0x0694_D52E, FnCreateSession);
        let destroy_sess = nv_fn!(0xDAD9_CFF8, FnDestroySession);
        let load_settings = nv_fn!(0x375D_BD6B, FnLoadSettings);
        let save_settings = nv_fn!(0xFCBC_7E14, FnSaveSettings);
        let get_base = nv_fn!(0xDA84_66A0, FnGetBaseProfile);
        let find_app = nv_fn!(0xEEE5_66B2, FnFindApp);
        let set_setting = nv_fn!(0x577D_D202, FnSetSetting);
        let del_setting = nv_fn!(0xE4A2_6362, FnDeleteSetting);

        let rc = init();
        if rc != 0 {
            return Err(format!("NVAPI Initialize failed ({})", rc));
        }

        let mut sess: usize = 0;
        let result = (|| -> Result<(usize, usize), String> {
            let rc = create_sess(&mut sess);
            if rc != 0 {
                return Err(format!("NVAPI CreateSession failed ({})", rc));
            }
            let rc = load_settings(sess);
            if rc != 0 {
                return Err(format!("NVAPI LoadSettings failed ({})", rc));
            }
            let mut base_prof: usize = 0;
            let rc = get_base(sess, &mut base_prof);
            if rc != 0 || base_prof == 0 {
                return Err(format!("NVAPI GetBaseProfile failed ({})", rc));
            }

            let mut pairs = Vec::new();
            for r in rows {
                pairs.push((r.nv_id, r.nv_val));
                if let Some((eid, eval)) = r.nv_extra {
                    pairs.push((eid, eval));
                }
            }

            let is_stock = preset_id == "stock";
            let struct_size: usize = 12_320;
            let struct_ver: u32 = (1u32 << 16) | (struct_size as u32);
            let mut applied = 0usize;
            let mut cleared = 0usize;

            for &(sid, val) in &pairs {
                if is_stock {
                    let drc = del_setting(sess, base_prof, sid);
                    if drc == 0 || drc == -160 {
                        applied += 1;
                        continue;
                    }
                }
                let mut buf = vec![0u8; struct_size];
                buf[0..4].copy_from_slice(&struct_ver.to_le_bytes());
                buf[4100..4104].copy_from_slice(&sid.to_le_bytes());
                buf[4104..4108].copy_from_slice(&0u32.to_le_bytes()); // NVDRS_DWORD_TYPE
                buf[8220..8224].copy_from_slice(&val.to_le_bytes());
                if set_setting(sess, base_prof, buf.as_ptr()) == 0 {
                    applied += 1;
                }
            }

            // Clear conflicting per-game Program Settings overrides so Global Settings apply cleanly
            for exe in target_exes {
                let mut wide: Vec<u16> = exe.encode_utf16().collect();
                wide.push(0);
                let mut app_buf = vec![0u8; 16_400];
                let app_ver: u32 = (1u32 << 16) | 12_296u32;
                app_buf[0..4].copy_from_slice(&app_ver.to_le_bytes());
                let mut game_prof: usize = 0;
                if find_app(sess, wide.as_ptr(), &mut game_prof, app_buf.as_mut_ptr()) == 0
                    && game_prof != 0
                    && game_prof != base_prof
                {
                    for &(sid, _) in &pairs {
                        if del_setting(sess, game_prof, sid) == 0 {
                            cleared += 1;
                        }
                    }
                }
            }

            let rc = save_settings(sess);
            if rc != 0 {
                return Err(format!("NVAPI SaveSettings failed ({})", rc));
            }
            Ok((applied, cleared))
        })();

        if sess != 0 {
            let _ = destroy_sess(sess);
        }
        let _ = unload();
        result
    }
}

fn apply_amd_umd_native(rows: &[RawSetting]) -> Result<usize, String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let class_path = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let class_key = hklm
        .open_subkey(class_path)
        .map_err(|e| format!("Cannot open Display Class key: {}", e))?;

    let mut target_subs = Vec::new();
    for sub in class_key.enum_keys().flatten() {
        if sub.len() == 4 && sub.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(ak) = class_key.open_subkey(&sub) {
                let pnp: String = ak.get_value("MatchingDeviceId").unwrap_or_default();
                if pnp.to_ascii_lowercase().contains("ven_1002") {
                    target_subs.push(sub);
                }
            }
        }
    }
    if target_subs.is_empty() {
        return Err("No active AMD Radeon adapter found in registry.".to_string());
    }

    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let bk_dir = backup_root().join(format!("amd-3d-{}", ts));
    let _ = fs::create_dir_all(&bk_dir);

    let mut max_applied = 0usize;
    for sub in &target_subs {
        let adapter_rel = format!(r"{}\{}", class_path, sub);
        let reg_full = format!(r"HKLM\{}\UMD", adapter_rel);
        let bk_file = bk_dir.join(format!("amd_umd_{}.reg", sub)).to_string_lossy().to_string();
        let _ = run_cmd("reg.exe", &["export", &reg_full, &bk_file, "/y"]);

        let adapter_key = hklm
            .open_subkey_with_flags(&adapter_rel, KEY_READ | KEY_WRITE)
            .map_err(|_| "Administrator permission needed to write AMD driver registry keys.".to_string())?;
        let (umd_key, _) = adapter_key
            .create_subkey("UMD")
            .map_err(|e| format!("Cannot open AMD UMD key: {}", e))?;

        let mut applied = 0usize;
        for r in rows {
            match r.reg_kind {
                "RootDWord" => {
                    if adapter_key.set_value(r.reg_key, &r.reg_dword).is_ok() {
                        applied += 1;
                    }
                }
                "HexByte" => {
                    let b = r.reg_str.as_bytes().first().copied().unwrap_or(b'1');
                    let data = winreg::RegValue {
                        bytes: vec![b, 0x00],
                        vtype: REG_BINARY,
                    };
                    if umd_key.set_raw_value(r.reg_key, &data).is_ok() {
                        applied += 1;
                    }
                }
                _ => {
                    if umd_key.set_value(r.reg_key, &r.reg_str).is_ok() {
                        applied += 1;
                    }
                    if let Some((ek, ev)) = r.extra_reg {
                        let _ = umd_key.set_value(ek, &ev);
                    }
                }
            }
        }
        max_applied = max_applied.max(applied);
    }
    Ok(max_applied)
}

fn apply_intel_native(rows: &[RawSetting]) -> Result<usize, String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let class_path = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let class_key = hklm
        .open_subkey(class_path)
        .map_err(|e| format!("Cannot open Display Class key: {}", e))?;

    let mut target_sub = None;
    for sub in class_key.enum_keys().flatten() {
        if sub.len() == 4 && sub.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(ak) = class_key.open_subkey(&sub) {
                let pnp: String = ak.get_value("MatchingDeviceId").unwrap_or_default();
                if pnp.to_ascii_lowercase().contains("ven_8086") {
                    target_sub = Some(sub);
                    break;
                }
            }
        }
    }
    let sub = target_sub.ok_or_else(|| "No active Intel Graphics adapter found in registry.".to_string())?;
    let adapter_rel = format!(r"{}\{}", class_path, sub);

    let adapter_key = hklm
        .open_subkey_with_flags(&adapter_rel, KEY_READ | KEY_WRITE)
        .map_err(|_| "Administrator permission needed to write Intel driver registry keys.".to_string())?;
    let (cfg_key, _) = adapter_key
        .create_subkey("BareFrame3D")
        .map_err(|e| format!("Cannot create Intel 3D subkey: {}", e))?;

    let mut applied = 0usize;
    for r in rows {
        if cfg_key.set_value(r.reg_key, &r.reg_dword).is_ok() {
            applied += 1;
        }
    }
    Ok(applied)
}

fn apply_windows_gpu_preference(game_id: &str, is_stock: bool) -> usize {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok((pref_key, _)) = hkcu.create_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences") else {
        return 0;
    };

    let mut paths = Vec::new();
    if game_id == "valorant" || game_id == "all" {
        let p = r"C:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe";
        if Path::new(p).exists() {
            paths.push(p.to_string());
        }
    }
    if game_id == "fortnite" || game_id == "all" {
        for root in [r"C:\Program Files\Epic Games\Fortnite", r"D:\Epic Games\Fortnite"] {
            let p = format!(r"{}\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe", root);
            if Path::new(&p).exists() {
                paths.push(p);
            }
        }
    }

    let mut count = 0usize;
    for p in paths {
        if is_stock {
            let _ = pref_key.delete_value(&p);
        } else {
            let _ = pref_key.set_value(&p, &"GpuPreference=2;");
        }
        count += 1;
    }
    count
}

#[derive(Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ApplyGpu3dInput {
    pub vendor: Option<String>,
    pub preset_id: Option<String>,
    pub game_id: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApplyGpu3dResponse {
    pub ok: bool,
    pub vendor: String,
    pub preset_id: String,
    pub target_label: String,
    pub applied: usize,
    pub cleared_conflicts: usize,
    pub gpu_pref_count: usize,
    pub requires_restart: bool,
}

pub fn apply_gpu3d_preset(opts: ApplyGpu3dInput) -> Result<ApplyGpu3dResponse, String> {
    let vendor = match opts.vendor.as_deref() {
        Some("amd") => "amd",
        Some("intel") => "intel",
        _ => "nvidia",
    };
    let preset_id = opts.preset_id.as_deref().unwrap_or("ultra_low");
    if !["ultra_low", "low", "stock", "native"].contains(&preset_id) {
        return Err(format!("Unknown 3D preset: {}", preset_id));
    }

    let profile = get_game_profile(opts.game_id.as_deref().unwrap_or("valorant"));
    let resolved = resolve_preset_settings(vendor, preset_id, &profile.id);

    let (target_label, applied, cleared_conflicts) = match vendor {
        "nvidia" => {
            let (app, clr) = apply_nvidia_drs_native(preset_id, &resolved, &profile.executables)?;
            ("NVIDIA Control Panel (Global Settings)".to_string(), app, clr)
        }
        "amd" => {
            let app = apply_amd_umd_native(&resolved)?;
            ("AMD Adrenalin (Global Graphics)".to_string(), app, 0)
        }
        _ => {
            let app = apply_intel_native(&resolved)?;
            ("Intel Graphics (Global Settings)".to_string(), app, 0)
        }
    };

    let gpu_pref_count = apply_windows_gpu_preference(&profile.id, preset_id == "stock");

    let mut snapshot = HashMap::new();
    for s in &resolved {
        snapshot.insert(s.key.to_string(), s.value.clone());
    }

    let mut saved = read_saved_state();
    saved.insert(
        vendor.to_string(),
        SavedVendorState {
            preset_id: preset_id.to_string(),
            game_id: profile.id.clone(),
            game_short_name: profile.short_name.clone(),
            target_label: target_label.clone(),
            snapshot,
            applied_at: chrono::Utc::now().to_rfc3339(),
        },
    );
    write_saved_state(&saved);

    Ok(ApplyGpu3dResponse {
        ok: true,
        vendor: vendor.to_string(),
        preset_id: preset_id.to_string(),
        target_label,
        applied,
        cleared_conflicts,
        gpu_pref_count,
        requires_restart: vendor != "nvidia",
    })
}
