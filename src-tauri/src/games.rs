use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use crate::util::{discover_steam_roots, local_appdata, user_home};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GameProfile {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub engine: String,
    pub anti_cheat: String,
    pub accent: String,
    pub executables: Vec<String>,
    pub defender_hint: String,
    pub config_title: String,
    pub config_summary: String,
    pub tweak_summary: String,
    pub launch_label: Option<String>,
    pub keep_processes: Vec<String>,
    pub vbs_note: String,
    pub has_telemetry: bool,
}

pub fn get_game_list() -> Vec<GameProfile> {
    vec![
        GameProfile {
            id: "valorant".into(),
            name: "VALORANT".into(),
            short_name: "VALORANT".into(),
            engine: "UE4 · DX11".into(),
            anti_cheat: "Riot Vanguard".into(),
            accent: "red".into(),
            executables: vec!["VALORANT-Win64-Shipping.exe".into()],
            defender_hint: "Riot Games & VALORANT AppData".into(),
            config_title: "VALORANT display & config".into(),
            config_summary: "Sets hidden sg.*Quality=0 and ImproveClarity=False while preserving resolution, sensitivity, and crosshairs.".into(),
            tweak_summary: "High process priority, Windows Security exclusions, display config & session statistics".into(),
            launch_label: Some("Launch VALORANT".into()),
            keep_processes: vec![],
            vbs_note: "Leaves TPM 2.0 & Secure Boot enabled for Vanguard. If your account receives VAN:RESTRICTION, restore VBS & Memory Integrity.".into(),
            has_telemetry: true,
        },
        GameProfile {
            id: "cs2".into(),
            name: "Counter-Strike 2".into(),
            short_name: "CS2".into(),
            engine: "Source 2 · DX11/Vulkan".into(),
            anti_cheat: "VAC · FACEIT AC".into(),
            accent: "blue".into(),
            executables: vec!["cs2.exe".into()],
            defender_hint: "Steam CS2 install folder".into(),
            config_title: "CS2 fullscreen & DPI scaling".into(),
            config_summary: "Disables Fullscreen Optimizations and enables High-DPI scaling override on cs2.exe without modifying your autoexec, resolution, or keybinds.".into(),
            tweak_summary: "High process priority on cs2.exe, Steam folder exclusions & fullscreen display flags".into(),
            launch_label: Some("Launch CS2".into()),
            keep_processes: vec!["steam".into(), "steamwebhelper".into()],
            vbs_note: "Compatible with VAC. If FACEIT Anti-Cheat requires Memory Integrity on your account, leave VBS enabled.".into(),
            has_telemetry: false,
        },
        GameProfile {
            id: "fortnite".into(),
            name: "Fortnite".into(),
            short_name: "Fortnite".into(),
            engine: "UE5 · DX12 / Perf".into(),
            anti_cheat: "EAC · BattlEye".into(),
            accent: "blue".into(),
            executables: vec!["FortniteClient-Win64-Shipping.exe".into()],
            defender_hint: "Epic Fortnite & FortniteGame AppData".into(),
            config_title: "Fortnite graphics & input".into(),
            config_summary: "Backs up GameUserSettings.ini and sets bShowGrass=False, bMotionBlur=False, and bDisableMouseAcceleration=True while preserving resolution, binds, and rendering mode.".into(),
            tweak_summary: "High process priority, Epic folder exclusions, input config & keeps Epic Launcher active".into(),
            launch_label: Some("Launch Fortnite".into()),
            keep_processes: vec!["EpicGamesLauncher".into()],
            vbs_note: "Compatible with Easy Anti-Cheat & BattlEye. Keeps TPM 2.0 & Secure Boot ON.".into(),
            has_telemetry: false,
        },
        GameProfile {
            id: "apex".into(),
            name: "Apex Legends".into(),
            short_name: "Apex Legends".into(),
            engine: "Source · DX11/DX12".into(),
            anti_cheat: "Easy Anti-Cheat".into(),
            accent: "red".into(),
            executables: vec!["r5apex.exe".into(), "r5apex_dx12.exe".into()],
            defender_hint: "Apex Legends install & Respawn Saved Games".into(),
            config_title: "Apex Legends display & VSync".into(),
            config_summary: "Backs up videoconfig.txt, disables VSync and backbuffer queuing, and disables Fullscreen Optimizations on r5apex executables.".into(),
            tweak_summary: "High process priority on r5apex (DX11 & DX12), folder exclusions & display flags".into(),
            launch_label: Some("Launch Apex Legends".into()),
            keep_processes: vec!["steam".into(), "steamwebhelper".into(), "EADesktop".into()],
            vbs_note: "Compatible with Easy Anti-Cheat. Leaves TPM 2.0 & Secure Boot untouched.".into(),
            has_telemetry: false,
        },
        GameProfile {
            id: "r6".into(),
            name: "Rainbow Six Siege".into(),
            short_name: "R6 Siege".into(),
            engine: "AnvilNext · DX11/DX12".into(),
            anti_cheat: "BattlEye".into(),
            accent: "blue".into(),
            executables: vec!["RainbowSix.exe".into(), "RainbowSix_DX12.exe".into()],
            defender_hint: "Rainbow Six Siege install & GameSettings folder".into(),
            config_title: "R6 Siege display settings".into(),
            config_summary: "Backs up GameSettings.ini and disables VSync, MotionBlur, LensEffects, and ZoomInDepthOfField while preserving resolution, aspect ratio, and sensitivity.".into(),
            tweak_summary: "High process priority on RainbowSix (DX11 & DX12), folder exclusions & display settings".into(),
            launch_label: Some("Launch R6 Siege".into()),
            keep_processes: vec!["steam".into(), "steamwebhelper".into(), "upc".into(), "UbisoftConnect".into()],
            vbs_note: "Compatible with BattlEye. Leaves TPM 2.0 & Secure Boot enabled.".into(),
            has_telemetry: false,
        },
        GameProfile {
            id: "all".into(),
            name: "All games (global)".into(),
            short_name: "All games".into(),
            engine: "Windows 10 & 11".into(),
            anti_cheat: "Vanguard · FACEIT · EAC · BE".into(),
            accent: "blue".into(),
            executables: vec![
                "VALORANT-Win64-Shipping.exe".into(),
                "cs2.exe".into(),
                "FortniteClient-Win64-Shipping.exe".into(),
                "r5apex.exe".into(),
                "r5apex_dx12.exe".into(),
                "RainbowSix.exe".into(),
                "RainbowSix_DX12.exe".into(),
            ],
            defender_hint: "Detected game installation folders".into(),
            config_title: "Global game profile".into(),
            config_summary: "Skips individual .ini file edits and applies Windows Game Mode, Game Bar Capture Off, and High process priority across supported titles.".into(),
            tweak_summary: "Full Windows, processor, power, USB, GPU & Ethernet configuration for all games".into(),
            launch_label: None,
            keep_processes: vec![],
            vbs_note: "Leaves TPM 2.0 & Secure Boot ON. Disables WSL2/Hyper-V until reverted.".into(),
            has_telemetry: true,
        },
    ]
}

pub fn get_game_profile(game_id: &str) -> GameProfile {
    let list = get_game_list();
    list.iter()
        .find(|g| g.id.eq_ignore_ascii_case(game_id))
        .cloned()
        .unwrap_or_else(|| list.into_iter().next().unwrap())
}

/// Pure native Rust local game detection (<0.5 ms, zero subprocess spawn).
pub fn detect_installed_games() -> HashMap<String, bool> {
    let steam_roots = discover_steam_roots();
    let has_steam_sub = |sub: &str| -> bool {
        steam_roots
            .iter()
            .any(|r| r.join("steamapps").join("common").join(sub).exists())
    };

    let local = local_appdata();
    let home = user_home();

    let has_val = local.join("VALORANT").join("Saved").join("Config").exists()
        || Path::new(r"C:\Riot Games\VALORANT").exists();
    let has_cs2 = has_steam_sub(r"Counter-Strike Global Offensive\game\bin\win64\cs2.exe");
    let has_fn = local
        .join("FortniteGame")
        .join("Saved")
        .join("Config")
        .join("WindowsClient")
        .exists()
        || Path::new(r"C:\Program Files\Epic Games\Fortnite").exists()
        || Path::new(r"D:\Epic Games\Fortnite").exists();
    let has_apex = has_steam_sub("Apex Legends")
        || home.join("Saved Games").join("Respawn").join("Apex").exists();
    let has_r6 = has_steam_sub("Tom Clancy's Rainbow Six Siege")
        || home
            .join("Documents")
            .join("My Games")
            .join("Rainbow Six - Siege")
            .exists();

    let mut map = HashMap::new();
    map.insert("valorant".into(), has_val);
    map.insert("cs2".into(), has_cs2);
    map.insert("fortnite".into(), has_fn);
    map.insert("apex".into(), has_apex);
    map.insert("r6".into(), has_r6);
    map.insert("all".into(), true);
    map
}
