#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audit;
mod boost;
mod game_settings;
mod gamemode;
mod games;
mod gpu3d;
mod network;
mod stress;
mod telemetry;
mod toolkit;
mod tweaks;
mod updater;
mod util;

use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use tauri::AppHandle;
use util::{backup_root, run_cmd, run_ps, CmdResult};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SupportConfig {
    kofi_url: &'static str,
    github_url: &'static str,
}

#[derive(Serialize)]
struct RelaunchAdminResponse {
    ok: bool,
    error: Option<String>,
}

#[tauri::command]
fn games_list() -> Vec<games::GameProfile> {
    games::get_game_list()
}

#[tauri::command]
async fn games_detect() -> Result<HashMap<String, bool>, String> {
    tokio::task::spawn_blocking(games::detect_installed_games)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn audit_run(game_id: Option<String>) -> Result<audit::SystemAuditResponse, String> {
    let gid = game_id.unwrap_or_else(|| "all".into());
    tokio::task::spawn_blocking(move || audit::run_system_audit(&gid))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn tweaks_list(game_id: Option<String>) -> Vec<tweaks::TweakListEntry> {
    tweaks::get_tweak_list(&game_id.unwrap_or_else(|| "all".into()))
}

#[tauri::command]
async fn tweaks_apply(
    app: AppHandle,
    ids: Vec<String>,
    game_id: Option<String>,
) -> Result<tweaks::ApplyTweaksResponse, String> {
    let gid = game_id.unwrap_or_else(|| "all".into());
    tokio::task::spawn_blocking(move || tweaks::apply_tweaks(&app, &ids, &gid))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tweaks_revert(
    app: AppHandle,
    ids: Vec<String>,
    game_id: Option<String>,
) -> Result<tweaks::RevertTweaksResponse, String> {
    let gid = game_id.unwrap_or_else(|| "all".into());
    tokio::task::spawn_blocking(move || tweaks::revert_tweaks(&app, &ids, &gid))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn telemetry_get() -> Result<telemetry::TelemetryResponse, String> {
    tokio::task::spawn_blocking(telemetry::get_valorant_telemetry)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn throttle_run(app: AppHandle) -> Result<stress::ThrottleResult, String> {
    tokio::task::spawn_blocking(move || stress::run_throttle_test(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn stress_ram(app: AppHandle) -> Result<stress::RamStressResult, String> {
    tokio::task::spawn_blocking(move || stress::run_ram_stress_test(Some(&app)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stress_gpu_sensors() -> Result<stress::GpuSensors, String> {
    tokio::task::spawn_blocking(stress::sample_gpu_sensors)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stress_latency(app: AppHandle) -> Result<stress::LatencyResult, String> {
    tokio::task::spawn_blocking(move || stress::run_latency_stress_test(Some(&app)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn gpu3d_detect() -> Result<gpu3d::DetectGpuResponse, String> {
    tokio::task::spawn_blocking(gpu3d::detect_gpu_driver)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn gpu3d_catalog(vendor: Option<String>, game_id: Option<String>) -> gpu3d::Gpu3dCatalog {
    gpu3d::get_gpu3d_catalog(
        vendor.as_deref().unwrap_or("nvidia"),
        game_id.as_deref().unwrap_or("all"),
    )
}

#[tauri::command]
async fn gpu3d_apply(opts: gpu3d::ApplyGpu3dInput) -> Result<gpu3d::ApplyGpu3dResponse, String> {
    tokio::task::spawn_blocking(move || gpu3d::apply_gpu3d_preset(opts))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn game_settings_catalog(
    game_id: Option<String>,
) -> Result<game_settings::GameSettingsCatalog, String> {
    let gid = game_id.unwrap_or_else(|| "valorant".into());
    tokio::task::spawn_blocking(move || game_settings::get_game_settings_catalog(&gid))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn game_settings_apply(
    opts: game_settings::ApplyGameSettingsInput,
) -> Result<game_settings::ApplyGameSettingsResponse, String> {
    tokio::task::spawn_blocking(move || game_settings::apply_game_settings(opts))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn game_settings_apply_fps_cap(
    game_id: Option<String>,
    target_fps: u32,
) -> Result<game_settings::ApplyGameSettingsResponse, String> {
    let gid = game_id.unwrap_or_else(|| "valorant".into());
    tokio::task::spawn_blocking(move || game_settings::apply_game_fps_cap(&gid, target_fps))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn game_settings_val_cloud_snapshot() -> Result<game_settings::ValorantCloudSnapshot, String> {
    tokio::task::spawn_blocking(game_settings::read_valorant_cloud_snapshot)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn bios_guide(vendor: Option<String>, model: Option<String>) -> stress::BiosGuide {
    stress::get_bios_guide(
        vendor.as_deref().unwrap_or(""),
        model.as_deref().unwrap_or(""),
    )
}

#[tauri::command]
async fn bios_reboot() -> Result<CmdResult, String> {
    tokio::task::spawn_blocking(stress::reboot_to_bios)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn system_reboot() -> Result<CmdResult, String> {
    tokio::task::spawn_blocking(|| {
        run_ps(r#"shutdown /r /t 8 /c "BareFrame: Restarting Windows to apply system changes...""#)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn boost_scan(game_id: Option<String>) -> Result<boost::ScanHogsResponse, String> {
    let gid = game_id.unwrap_or_else(|| "all".into());
    tokio::task::spawn_blocking(move || boost::scan_background_hogs(&gid))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn boost_purge(names: Vec<String>) -> Result<boost::PurgeHogsResponse, String> {
    tokio::task::spawn_blocking(move || boost::purge_background_hogs(&names))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn boost_launch_game(game_id: Option<String>) -> Result<CmdResult, String> {
    let gid = game_id.unwrap_or_else(|| "all".into());
    tokio::task::spawn_blocking(move || boost::launch_game(&gid))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cleaner_status() -> Result<toolkit::CleanStatusResponse, String> {
    tokio::task::spawn_blocking(toolkit::get_cleaner_status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cleaner_run(
    opts: Option<toolkit::CleanRunInput>,
) -> Result<toolkit::CleanRunResponse, String> {
    let input = opts.unwrap_or_default();
    tokio::task::spawn_blocking(move || toolkit::run_cleaner(input))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn dns_benchmark() -> Result<toolkit::DnsBenchmarkResponse, String> {
    tokio::task::spawn_blocking(toolkit::benchmark_dns)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn dns_apply(provider_id: String) -> Result<toolkit::ApplyDnsResponse, String> {
    tokio::task::spawn_blocking(move || toolkit::apply_dns_provider(&provider_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn net_route_inspect() -> Result<toolkit::NetRouteInspectResponse, String> {
    tokio::task::spawn_blocking(toolkit::inspect_network_routing)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn net_route_optimize() -> Result<toolkit::NetRouteActionResponse, String> {
    tokio::task::spawn_blocking(toolkit::optimize_network_routing_and_stack)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn net_route_flush() -> Result<toolkit::NetRouteActionResponse, String> {
    tokio::task::spawn_blocking(toolkit::flush_network_routes)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn net_region_ping(game_id: Option<String>) -> Result<network::RegionPingResponse, String> {
    let gid = game_id.unwrap_or_else(|| "valorant".into());
    tokio::task::spawn_blocking(move || network::ping_game_regions(&gid))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn net_mtu_find() -> Result<network::MtuProbeResponse, String> {
    tokio::task::spawn_blocking(network::find_optimal_mtu)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn net_mtu_apply(mtu: u32) -> Result<network::NetActionResponse, String> {
    tokio::task::spawn_blocking(move || network::apply_mtu(mtu))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn net_route_trace(target: String) -> Result<network::RouteTraceResponse, String> {
    tokio::task::spawn_blocking(move || network::trace_game_route(&target))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn net_warp_status() -> Result<network::WarpStatusResponse, String> {
    tokio::task::spawn_blocking(network::get_warp_status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn net_warp_toggle(connect: bool) -> Result<network::NetActionResponse, String> {
    tokio::task::spawn_blocking(move || network::toggle_warp(connect))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn gamemode_status() -> gamemode::TimerStatusResponse {
    gamemode::get_gamemode_status()
}

#[tauri::command]
fn gamemode_timer_set(enable: bool) -> Result<gamemode::TimerStatusResponse, String> {
    gamemode::set_precision_timer(enable)
}

#[tauri::command]
fn gamemode_watcher_set(
    app: AppHandle,
    enable: bool,
    game_id: Option<String>,
) -> gamemode::TimerStatusResponse {
    gamemode::set_auto_watcher(app, enable, &game_id.unwrap_or_else(|| "valorant".into()))
}

#[tauri::command]
fn gamemode_set_options(
    auto_close_hogs: Option<bool>,
    auto_standby_guard: Option<bool>,
) -> gamemode::TimerStatusResponse {
    gamemode::set_session_options(auto_close_hogs, auto_standby_guard)
}

#[tauri::command]
async fn gamemode_overlays() -> Result<gamemode::OverlayScanResponse, String> {
    tokio::task::spawn_blocking(gamemode::scan_gpu_contention)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn backups_open() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        let bk = backup_root();
        let _ = fs::create_dir_all(&bk);
        let s = bk.to_string_lossy().to_string();
        let _ = run_cmd("explorer.exe", &[&s]);
        s
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn support_config() -> SupportConfig {
    SupportConfig {
        kofi_url: "https://ko-fi.com/bareframe",
        github_url: "https://github.com/BareFrame/BareFrame",
    }
}

pub fn is_allowed_external_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_control())
    {
        return false;
    }

    let parsed = match reqwest::Url::parse(trimmed) {
        Ok(u) => u,
        Err(_) => return false,
    };

    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
    {
        return false;
    }

    let host = match parsed.host_str() {
        Some(h) => h.to_ascii_lowercase(),
        None => return false,
    };

    if matches!(
        host.as_str(),
        "github.com"
            | "www.github.com"
            | "bareframe.github.io"
            | "ko-fi.com"
            | "www.ko-fi.com"
            | "signpath.io"
            | "www.signpath.io"
            | "signpath.org"
            | "www.signpath.org"
            | "1.1.1.1"
            | "one.one.one.one"
    ) {
        return true;
    }

    if let Some(sub) = host.strip_suffix(".supabase.co") {
        return !sub.is_empty()
            && !sub.contains('.')
            && sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    }

    false
}

#[tauri::command]
async fn external_open(url: String) -> Result<bool, String> {
    if !is_allowed_external_url(&url) {
        return Ok(false);
    }
    let clean = reqwest::Url::parse(url.trim())
        .map(|u| u.to_string())
        .map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        util::open_shell_uri(&clean);
        true
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn app_version() -> &'static str {
    APP_VERSION
}

fn pending_admin_action_path() -> Option<std::path::PathBuf> {
    // 1. If launched with --pending-action-file <path>, always read from that exact file
    //    (works even across split Standard/Admin Windows accounts where %APPDATA% differs).
    let args: Vec<String> = std::env::args().collect();
    for pair in args.windows(2) {
        if pair[0] == "--pending-action-file" && !pair[1].trim().is_empty() {
            return Some(std::path::PathBuf::from(&pair[1]));
        }
    }
    let appdata = std::env::var("APPDATA").ok()?;
    Some(std::path::PathBuf::from(appdata).join("BareFrame").join("pending_admin_action.json"))
}

#[tauri::command]
fn take_pending_admin_action() -> Option<String> {
    let path = pending_admin_action_path()?;
    let raw = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    if raw.trim().is_empty() {
        None
    } else {
        Some(raw)
    }
}

#[tauri::command]
async fn system_relaunch_admin(
    app: AppHandle,
    pending_action: Option<String>,
) -> Result<RelaunchAdminResponse, String> {
    let mut written_path: Option<std::path::PathBuf> = None;
    if let Some(raw) = pending_action.as_ref().filter(|s| !s.trim().is_empty()) {
        if let Some(appdata) = std::env::var("APPDATA").ok() {
            let path = std::path::PathBuf::from(appdata)
                .join("BareFrame")
                .join("pending_admin_action.json");
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::write(&path, raw).is_ok() {
                written_path = Some(path);
            }
        }
    }

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let escaped_exe = exe.to_string_lossy().replace('\'', "''");
    let script = if let Some(ref p) = written_path {
        let escaped_p = p.to_string_lossy().replace('\'', "''");
        format!(
            "Start-Process -FilePath '{}' -ArgumentList @('--pending-action-file', '{}') -Verb RunAs",
            escaped_exe, escaped_p
        )
    } else {
        format!("Start-Process -FilePath '{}' -Verb RunAs", escaped_exe)
    };
    let res = tokio::task::spawn_blocking(move || run_ps(&script))
        .await
        .map_err(|e| e.to_string())?;

    if res.code == 0 {
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            app.exit(0);
        });
        Ok(RelaunchAdminResponse { ok: true, error: None })
    } else {
        if let Some(path) = written_path {
            let _ = std::fs::remove_file(path);
        }
        Ok(RelaunchAdminResponse {
            ok: false,
            error: Some(if res.stderr.is_empty() {
                "Permission canceled".into()
            } else {
                res.stderr
            }),
        })
    }
}

#[tauri::command]
fn get_local_owner_hint() -> Option<serde_json::Value> {
    let appdata = std::env::var("APPDATA").ok()?;
    let path = std::path::PathBuf::from(appdata)
        .join("BareFrame")
        .join("owner_profile.json");
    let raw = std::fs::read_to_string(path).ok()?;
    let parsed: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let email = parsed.get("email")?.as_str()?.trim().to_ascii_lowercase();
    if email != "bareframeapp@gmail.com" && email != "makafk34@gmail.com" {
        return None;
    }
    Some(parsed)
}

#[tauri::command]
async fn updater_check() -> Result<updater::UpdateCheckResponse, String> {
    updater::check_for_update(APP_VERSION).await
}

#[tauri::command]
async fn updater_install(
    app: AppHandle,
    info: updater::InstallUpdateInput,
) -> Result<updater::InstallUpdateResponse, String> {
    updater::install_update(app, APP_VERSION, info).await
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            gamemode::restore_saved_state(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            games_list,
            games_detect,
            audit_run,
            tweaks_list,
            tweaks_apply,
            tweaks_revert,
            telemetry_get,
            throttle_run,
            stress_ram,
            stress_gpu_sensors,
            stress_latency,
            gpu3d_detect,
            gpu3d_catalog,
            gpu3d_apply,
            game_settings_catalog,
            game_settings_apply,
            game_settings_apply_fps_cap,
            game_settings_val_cloud_snapshot,
            bios_guide,
            bios_reboot,
            system_reboot,
            boost_scan,
            boost_purge,
            boost_launch_game,
            cleaner_status,
            cleaner_run,
            dns_benchmark,
            dns_apply,
            net_route_inspect,
            net_route_optimize,
            net_route_flush,
            net_region_ping,
            net_mtu_find,
            net_mtu_apply,
            net_route_trace,
            net_warp_status,
            net_warp_toggle,
            gamemode_status,
            gamemode_timer_set,
            gamemode_watcher_set,
            gamemode_set_options,
            gamemode_overlays,
            backups_open,
            support_config,
            external_open,
            app_version,
            get_local_owner_hint,
            take_pending_admin_action,
            system_relaunch_admin,
            updater_check,
            updater_install,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BareFrame Tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_game_settings_catalogs_and_patchers() {
        for gid in ["valorant", "cs2", "fortnite", "apex", "r6"] {
            let cat = game_settings::get_game_settings_catalog(gid);
            assert_eq!(cat.game_id, gid);
            assert_eq!(cat.presets.len(), 4);
            assert!(cat.fields.len() >= 9);
            for p in &cat.presets {
                for f in &cat.fields {
                    let val = p.values.get(&f.key).expect("preset covers every field");
                    assert!(
                        f.options.iter().any(|o| &o.value == val),
                        "Invalid preset value {} for {}.{}",
                        val,
                        gid,
                        f.key
                    );
                }
            }
        }

        let ini = "[ScalabilityGroups]\nsg.ShadowQuality=3\n";
        let patched_ini = game_settings::patch_ini_content(
            ini,
            &[
                ("ScalabilityGroups".into(), "sg.ShadowQuality".into(), "0".into()),
                ("ScalabilityGroups".into(), "sg.TextureQuality".into(), "1".into()),
            ],
        );
        let parsed_ini = game_settings::parse_ini_values(&patched_ini);
        assert_eq!(parsed_ini.get("sg.ShadowQuality").map(String::as_str), Some("0"));
        assert_eq!(parsed_ini.get("sg.TextureQuality").map(String::as_str), Some("1"));

        let kv = "\"video.cfg\"\n{\n\t\"setting.mat_vsync\"\t\t\"1\"\n}\n";
        let patched_kv = game_settings::patch_kv_content(
            kv,
            &[
                ("setting.mat_vsync".into(), "0".into()),
                ("setting.r_low_latency".into(), "2".into()),
            ],
        );
        let parsed_kv = game_settings::parse_kv_values(&patched_kv);
        assert_eq!(parsed_kv.get("setting.mat_vsync").map(String::as_str), Some("0"));
        assert_eq!(parsed_kv.get("setting.r_low_latency").map(String::as_str), Some("2"));
    }

    #[test]
    fn test_semver_comparison() {
        assert!(updater::is_newer_version("v0.2.0", "0.1.18"));
        assert!(updater::is_newer_version("0.2.1", "0.2.0"));
        assert!(!updater::is_newer_version("0.2.0", "0.2.0"));
        assert!(!updater::is_newer_version("0.1.18", "0.2.0"));
        assert_eq!(updater::format_bytes(204_800), "200 KB");
        assert_eq!(updater::format_bytes(3_670_016), "3.5 MB");
    }

    #[test]
    fn test_game_profiles_and_tweaks_groups() {
        let games_list = games::get_game_list();
        assert_eq!(games_list.len(), 6);
        assert_eq!(games_list[0].id, "all");
        let valid_groups = [
            "CPU & power",
            "Input & USB",
            "Hardware & network",
            "Game & graphics",
            "Windows debloat",
            "Memory & security",
        ];
        for g in &games_list {
            let tw = tweaks::get_tweak_list(&g.id);
            assert_eq!(tw.len(), 85);
            let safe_count = tw.iter().filter(|t| !t.opt_in).count();
            assert_eq!(safe_count, 80);
            for t in tw {
                assert!(valid_groups.contains(&t.group.as_str()), "Invalid group: {}", t.group);
                assert!(!t.undo.trim().is_empty(), "Missing undo description for {}", t.id);
            }
        }
    }

    #[test]
    fn test_security_url_validation() {
        assert!(updater::is_trusted_release_download_url(
            "https://github.com/BareFrame/BareFrame/releases/download/v0.2.3/BareFrame-Setup.exe"
        ));
        assert!(updater::is_trusted_release_download_url(
            "https://github.com/bareframe/BareFrame/releases/latest/download/BareFrame-Portable.exe"
        ));
        assert!(!updater::is_trusted_release_download_url(
            "https://github.com/BareFrame/BareFrame/releases/download/../../attacker/evil.exe"
        ));
        assert!(!updater::is_trusted_release_download_url(
            "https://github.com.evil.org/BareFrame/BareFrame/releases/download/v1/BareFrame-Setup.exe"
        ));
        assert!(!updater::is_trusted_release_download_url(
            "http://github.com/BareFrame/BareFrame/releases/download/v1/BareFrame-Setup.exe"
        ));

        assert!(is_allowed_external_url("https://github.com/BareFrame/BareFrame"));
        assert!(is_allowed_external_url("https://ko-fi.com/bareframe"));
        assert!(is_allowed_external_url("https://bareframe.github.io/BareFrame/"));
        assert!(is_allowed_external_url("https://xyzcompany123.supabase.co/auth/v1/authorize?provider=github"));
        assert!(!is_allowed_external_url("javascript:alert(1)"));
        assert!(!is_allowed_external_url("file:///C:/Windows/System32/cmd.exe"));
        assert!(!is_allowed_external_url("https://evil.example.com/github.com"));
        assert!(!is_allowed_external_url("https://user:pass@github.com/BareFrame/BareFrame"));
    }

    #[test]
    fn test_tweak_scripts_registry_and_keyboard_safety() {
        let games_list = games::get_game_list();
        for g in &games_list {
            let defs = tweaks::build_tweaks(&g.id);
            for d in &defs {
                for (phase, script) in [("apply", &d.apply_ps), ("revert", &d.revert_ps)] {
                    for line in script.lines() {
                        let lower = line.to_ascii_lowercase();
                        if lower.contains("new-item") && lower.contains("-force") {
                            assert!(
                                lower.contains("-itemtype directory"),
                                "Destructive registry New-Item -Force found in {} ({} for {}): {}",
                                d.meta.id,
                                phase,
                                g.id,
                                line.trim()
                            );
                        }
                    }
                }
            }

            let hid = defs.iter().find(|d| d.meta.id == "hid_queue_size").unwrap();
            for key in [
                "ConnectMultiplePorts",
                "KeyboardDeviceBaseName",
                "MaximumPortsServiced",
                "SendOutputToAllPorts",
                "MouseDeviceBaseName",
            ] {
                assert!(hid.apply_ps.contains(key), "hid_queue_size apply missing guard for {}", key);
                assert!(hid.revert_ps.contains(key), "hid_queue_size revert missing guard for {}", key);
            }

            let acc = defs.iter().find(|d| d.meta.id == "accessibility_hotkeys").unwrap();
            for key in ["AutoRepeatDelay", "AutoRepeatRate", "BounceTime", "DelayBeforeAcceptance"] {
                assert!(acc.apply_ps.contains(key), "accessibility_hotkeys apply missing guard for {}", key);
                assert!(acc.revert_ps.contains(key), "accessibility_hotkeys revert missing guard for {}", key);
            }

            let gpu = defs.iter().find(|d| d.meta.id == "gpu_msi").unwrap();
            assert!(
                gpu.apply_ps.contains("isGpuOrAudio") && !gpu.apply_ps.contains("USBXHCI"),
                "gpu_msi must filter to Display/MEDIA GPU devices"
            );
        }
    }

    #[test]
    fn test_gpu3d_game_aware_presets_and_detection() {
        let val = gpu3d::get_gpu3d_catalog("nvidia", "valorant");
        let fn_cat = gpu3d::get_gpu3d_catalog("nvidia", "fortnite");
        let cs2 = gpu3d::get_gpu3d_catalog("nvidia", "cs2");

        let val_ultra = &val.presets[0].settings;
        let fn_ultra = &fn_cat.presets[0].settings;
        let cs2_ultra = &cs2.presets[0].settings;

        assert_eq!(val_ultra.iter().find(|s| s.key == "threaded").unwrap().value, "On");
        assert_eq!(val_ultra.iter().find(|s| s.key == "low_latency").unwrap().value, "Ultra");
        assert_eq!(fn_ultra.iter().find(|s| s.key == "threaded").unwrap().value, "Auto");
        assert_eq!(fn_ultra.iter().find(|s| s.key == "low_latency").unwrap().value, "On");
        assert_eq!(cs2_ultra.iter().find(|s| s.key == "low_latency").unwrap().value, "On");

        let det = gpu3d::detect_gpu_driver();
        assert!(!det.primary.name.is_empty());
    }

    #[test]
    fn test_valorant_log_parser() {
        let mock_log = "
            [2026.11.28] End of Round Perf statistics
            Round 4 Performance:
            Total Frames: 12000
            Total Time(secs): 40.0
            Avg.Frametime (ms): 3.33
            Game Thread Frames Under 1 fps: 0
            Game Thread Frames Over 120 fps: 600
            Game Thread Frames Over 144 fps: 600
            Game Thread Frames Over 240 fps: 6000
            Game Thread Frames Over 360 fps: 3000
            Game Thread Frames Over 480 fps: 1800
            Avg. Engine Latency (ms): 4.20
            Avg. Work (ms): 2.80
            GPU Time(mean): 2.10
            Valorant CPU Util(mean): 42
            System Memory Util(mean): 51.2
            RHI: D3D11
        ";
        let blocks = telemetry::parse_val_log_content(mock_log, "ShooterGame.log", "2026-11-28T00:00:00Z", "Nov 28");
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].avg_fps, 300);
        assert_eq!(blocks[0].pct_under240, 10.0);
        assert_eq!(blocks[0].pct_over240, 90.0);
        assert_eq!(blocks[0].bottleneck, "CPU-Bound");
    }

    #[test]
    fn test_boost_scan_excludes_riot_client_services() {
        let scan = boost::scan_background_hogs("valorant");
        assert!(scan.total_ram_gb > 1.0);
        assert!(!scan.hogs.iter().any(|h| h.name.eq_ignore_ascii_case("RiotClientServices")));
    }

    #[test]
    fn test_native_ram_stress_speed_and_integrity() {
        let res = stress::run_ram_stress_test(None);
        assert_eq!(res.samples.len(), 6);
        assert_eq!(res.errors, 0);
        assert!(res.avg_gbs > 1.0);
    }

    #[test]
    fn test_live_system_audit_and_json_contract() {
        let audit_res = audit::run_system_audit("valorant").expect("audit should succeed");
        let val = serde_json::to_value(&audit_res).expect("serialize audit");
        assert!(val.get("isAdmin").is_some());
        assert!(val.get("score").is_some());
        let hw = val.get("hardware").expect("hardware obj");
        for key in [
            "cpuName", "cpuCores", "cpuThreads", "cpuBaseMHz",
            "gpuName", "gpuDriver", "refreshRate", "resolution",
            "rebarMB", "ramTotalGB", "ramFreeGB", "ramSticks",
            "ramSpeedMHz", "boardVendor", "boardModel", "biosVersion",
            "osCaption", "osBuild", "nicName", "activePowerPlan",
        ] {
            assert!(hw.get(key).is_some(), "Missing hardware JSON key: {}", key);
        }
        let status = val.get("status").expect("status obj");
        for t in tweaks::get_tweak_list("valorant") {
            assert!(status.get(&t.id).is_some(), "Missing status key for tweak: {}", t.id);
        }

        let clean_st = toolkit::get_cleaner_status();
        assert!(clean_st.total_ram_gb > 1.0);

        let dns_res = toolkit::benchmark_dns();
        assert_eq!(dns_res.providers.len(), 4);
    }
}
