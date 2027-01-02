use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use sysinfo::{ProcessesToUpdate, System};
use winreg::enums::*;
use winreg::RegKey;
use crate::games::get_game_profile;
use crate::util::{discover_steam_roots, is_elevated, local_appdata, round1, run_cmd, run_ps, user_home};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HardwareInfo {
    pub cpu_name: String,
    pub cpu_cores: usize,
    pub cpu_threads: usize,
    #[serde(rename = "cpuBaseMHz")]
    pub cpu_base_mhz: u64,
    pub gpu_name: String,
    pub gpu_driver: String,
    pub gpu_temp_c: Option<i64>,
    pub refresh_rate: u32,
    pub max_refresh_rate: u32,
    pub resolution: String,
    #[serde(rename = "rebarMB")]
    pub rebar_mb: u64,
    #[serde(rename = "ramTotalGB")]
    pub ram_total_gb: f64,
    #[serde(rename = "ramFreeGB")]
    pub ram_free_gb: f64,
    pub ram_sticks: usize,
    #[serde(rename = "ramSpeedMHz")]
    pub ram_speed_mhz: u64,
    pub board_vendor: String,
    pub board_model: String,
    pub bios_version: String,
    pub os_caption: String,
    pub os_build: String,
    pub nic_name: String,
    pub active_power_plan: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct AuditStatus {
    // 1. CPU & power
    pub mmcss_scheduler: bool,
    pub kernel_timer: bool,
    pub power_plan: bool,
    pub cpu_idle_states: bool,
    pub audio_mmcss_lowlat: bool,
    pub cpu_pcore_pin: bool,
    pub fast_startup_off: bool,
    pub win_hibernation_off: bool,
    pub power_away_mode_off: bool,
    pub cpu_turbo_boost_ac: bool,
    pub win_shutdown_speed: bool,
    pub pcie_aspm_ac_off: bool,
    pub usb_hub_idle_off: bool,
    pub audio_apo_disable: bool,
    pub audio_ducking_off: bool,
    // 2. Input & USB
    pub raw_mouse_input: bool,
    pub hid_queue_size: bool,
    pub mouse_polling_stability: bool,
    pub keyboard_repeat_rate: bool,
    pub disable_pointer_trails_snap: bool,
    pub mouse_hover_delay_zero: bool,
    pub mouse_aero_shake_off: bool,
    pub gamepad_bar_button_off: bool,
    pub touch_ink_workspace_off: bool,
    pub csrss_priority: bool,
    pub accessibility_hotkeys: bool,
    pub usb_power: bool,
    // 3. Hardware & network
    pub ethernet_latency: bool,
    pub tcp_nodelay: bool,
    pub wifi_antispike: bool,
    pub net_routing_opt: bool,
    pub pc_network_stack: bool,
    pub game_qos_dscp: bool,
    pub bandwidth_spike_guard: bool,
    pub nvme_storage: bool,
    pub dns_negative_cache_off: bool,
    pub network_offload_rsc_opt: bool,
    pub smb_bandwidth_throttling_off: bool,
    pub ipv4_prefer_over_ipv6: bool,
    pub storage_ntfs_mft_zone: bool,
    pub audio_system_sounds_mute: bool,
    // 4. Game & graphics
    pub gpu_msi: bool,
    pub gpu_high_perf_pin: bool,
    pub hags_flip_model: bool,
    pub dxgkrnl_frame_latency: bool,
    pub user_gaming: bool,
    pub game_config: bool,
    pub nvidia_shadowplay: bool,
    pub nvidia_app_filters: bool,
    pub nvidia_shader_cache: bool,
    pub vrr_autohdr_opt: bool,
    pub monitor_max_refresh: bool,
    pub win_visual_fx_perf: bool,
    pub dwm_smooth_scroll_off: bool,
    pub game_bar_tips_off: bool,
    pub wallpaper_slideshow_off: bool,
    pub icm_auto_calibration_off: bool,
    pub telemetry_policy_min: bool,
    pub game_focus_dnd: bool,
    pub gamedvr_policy_off: bool,
    pub amd_ulps_off: bool,
    pub mpo_toggle: bool,
    pub nvidia_pstate: bool,
    // 5. Windows debloat
    pub edge_webview_bloat: bool,
    pub win11_ai_widgets: bool,
    pub app_hw_accel_guard: bool,
    pub bg_maintenance_off: bool,
    pub windows_update_active_hours: bool,
    pub bg_apps_policy_off: bool,
    pub win_feedback_wer_off: bool,
    pub win_tips_suggestions_off: bool,
    pub start_bing_search_off: bool,
    pub activity_history_timeline_off: bool,
    pub advertising_id_off: bool,
    pub location_tracking_off: bool,
    pub clipboard_cloud_sync_off: bool,
    pub consumer_features_off: bool,
    pub search_indexing_off: bool,
    pub extra_services: bool,
    // 6. Memory & security
    pub memory_services: bool,
    pub defender_exclusions: bool,
    pub prefetch_ssd_clean: bool,
    pub large_system_cache_off: bool,
    pub crash_minidump_only: bool,
    pub baremetal_vbs: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AuditDetails {
    pub usb_saving_count: usize,
    pub nic_enabled_count: usize,
    pub vbs_status: i32,
    pub hvci_running: bool,
    pub nv_overlay_running: bool,
    pub mem_comp_off: bool,
    pub sys_main: String,
    pub diag_track: String,
    pub dyn_tick_off: bool,
    pub game_config_note: String,
    pub gpu_msi_ok: bool,
    pub gpu_high_prio: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Bottleneck {
    pub severity: String,
    pub title: String,
    pub detail: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SystemAuditResponse {
    pub game_id: String,
    pub is_admin: bool,
    pub is_laptop: bool,
    pub game_installed: bool,
    pub hardware: HardwareInfo,
    pub status: AuditStatus,
    pub details: AuditDetails,
    pub score: u32,
    pub bottlenecks: Vec<Bottleneck>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WmiProbe {
    #[serde(default)]
    ram_sticks: usize,
    #[serde(default)]
    ram_speed_mhz: u64,
    #[serde(default)]
    usb_saving_count: usize,
    #[serde(default)]
    nic_name: String,
    #[serde(default)]
    nic_enabled_count: usize,
    #[serde(default)]
    wifi_spike_count: usize,
    #[serde(default)]
    vbs_status: i32,
    #[serde(default)]
    hvci_running: bool,
    #[serde(default)]
    def_ok: bool,
    #[serde(default)]
    dyn_tick_off: bool,
}

fn detect_laptop_native() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    unsafe {
        let mut sps: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut sps) != 0 {
            sps.BatteryFlag != 128 && sps.BatteryFlag != 255
        } else {
            false
        }
    }
}

fn detect_display_native() -> (String, u32, u32) {
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
    unsafe {
        let mut dm: DEVMODEW = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) != 0
            && dm.dmPelsWidth > 0
            && dm.dmPelsHeight > 0
        {
            let cur_w = dm.dmPelsWidth;
            let cur_h = dm.dmPelsHeight;
            let cur_bpp = dm.dmBitsPerPel;
            let cur_hz = dm.dmDisplayFrequency.max(60);
            let mut max_hz = cur_hz;
            let mut mode_idx: u32 = 0;
            loop {
                let mut m: DEVMODEW = std::mem::zeroed();
                m.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
                if EnumDisplaySettingsW(std::ptr::null(), mode_idx, &mut m) == 0 {
                    break;
                }
                if m.dmPelsWidth == cur_w
                    && m.dmPelsHeight == cur_h
                    && (cur_bpp == 0 || m.dmBitsPerPel == cur_bpp)
                    && m.dmDisplayFrequency > max_hz
                {
                    max_hz = m.dmDisplayFrequency;
                }
                mode_idx += 1;
                if mode_idx > 2048 {
                    break;
                }
            }
            (format!("{}x{}", cur_w, cur_h), cur_hz, max_hz)
        } else {
            ("1920x1080".into(), 60, 60)
        }
    }
}

fn service_start_label(hklm: &RegKey, svc_name: &str) -> String {
    let path = format!(r"SYSTEM\CurrentControlSet\Services\{}", svc_name);
    match hklm.open_subkey(&path).and_then(|k| k.get_value::<u32, _>("Start")) {
        Ok(4) => "Disabled".into(),
        Ok(3) => "Manual".into(),
        Ok(2) => "Automatic".into(),
        _ => "Unknown".into(),
    }
}

fn check_game_config_native(game_id: &str) -> (bool, bool, String) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let layers_key = hkcu
        .open_subkey(r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers")
        .ok();

    let has_layer_matching = |needle: &str| -> bool {
        if let Some(ref k) = layers_key {
            for (name, val) in k.enum_values().flatten() {
                if name.to_ascii_lowercase().contains(needle) {
                    let s = val.to_string();
                    if s.contains("DISABLEDXMAXIMIZEDWINDOWEDMODE") {
                        return true;
                    }
                }
            }
        }
        false
    };

    match game_id {
        "valorant" => {
            let root = local_appdata().join("VALORANT").join("Saved").join("Config");
            if !root.exists() {
                return (false, true, String::new());
            }
            let sg_re = Regex::new(r"(?m)^sg\.[A-Za-z]+Quality=[1-9]").unwrap();
            let mut non_zero = 0usize;
            let mut imp_clarity = false;
            fn walk_val(dir: &Path, sg_re: &Regex, non_zero: &mut usize, imp_clarity: &mut bool) {
                if let Ok(entries) = fs::read_dir(dir) {
                    for e in entries.flatten() {
                        let p = e.path();
                        let s = p.to_string_lossy();
                        if s.contains("_backup") {
                            continue;
                        }
                        if p.is_dir() {
                            walk_val(&p, sg_re, non_zero, imp_clarity);
                        } else if let Some(fname) = p.file_name().and_then(|f| f.to_str()) {
                            if fname.eq_ignore_ascii_case("GameUserSettings.ini") {
                                if let Ok(txt) = fs::read_to_string(&p) {
                                    *non_zero += sg_re.find_iter(&txt).count();
                                }
                            } else if fname.eq_ignore_ascii_case("RiotUserSettings.ini") {
                                if let Ok(txt) = fs::read_to_string(&p) {
                                    if txt.contains("ImproveClarity=True") {
                                        *imp_clarity = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            walk_val(&root, &sg_re, &mut non_zero, &mut imp_clarity);
            let ok = non_zero == 0 && !imp_clarity;
            let note = if !ok {
                format!(
                    "Found {} non-zero scalability value(s){}",
                    non_zero,
                    if imp_clarity { " and ImproveClarity=True" } else { "" }
                )
            } else {
                String::new()
            };
            (true, ok, note)
        }
        "cs2" => {
            let has_layer = has_layer_matching("cs2.exe");
            let roots = discover_steam_roots();
            let on_disk = roots.iter().any(|r| {
                r.join(r"steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe")
                    .exists()
            });
            let installed = has_layer || on_disk;
            let ok = !installed || has_layer;
            let note = if !ok {
                "Windows Fullscreen Optimizations are still active on cs2.exe.".into()
            } else {
                String::new()
            };
            (installed, ok, note)
        }
        "fortnite" => {
            let ini = local_appdata().join(r"FortniteGame\Saved\Config\WindowsClient\GameUserSettings.ini");
            if !ini.exists() {
                return (false, true, String::new());
            }
            let txt = fs::read_to_string(&ini).unwrap_or_default();
            let re = Regex::new(r"(?m)^(bShowGrass=True|bMotionBlur=True|bDisableMouseAcceleration=False)").unwrap();
            let ok = !re.is_match(&txt);
            let note = if !ok {
                "Fortnite GameUserSettings.ini still has MotionBlur, Grass, or Mouse Acceleration enabled.".into()
            } else {
                String::new()
            };
            (true, ok, note)
        }
        "apex" => {
            let cfg = user_home().join(r"Saved Games\Respawn\Apex\local\videoconfig.txt");
            let has_layer = has_layer_matching("r5apex");
            let installed = cfg.exists() || has_layer;
            if !cfg.exists() {
                return (installed, true, String::new());
            }
            let txt = fs::read_to_string(&cfg).unwrap_or_default();
            let re = Regex::new(r#""setting\.mat_vsync_mode"\s+"[1-9]""#).unwrap();
            let ok = !re.is_match(&txt) && has_layer;
            let note = if !ok {
                "Apex videoconfig or Fullscreen Optimization flags can be tightened.".into()
            } else {
                String::new()
            };
            (installed, ok, note)
        }
        "r6" => {
            let root = user_home().join(r"Documents\My Games\Rainbow Six - Siege");
            if !root.exists() {
                return (false, true, String::new());
            }
            let re = Regex::new(r"(?m)^(VSync=[1-9]|MotionBlur=[1-9]|LensEffects=[1-9])").unwrap();
            let mut dirty = false;
            fn walk_r6(dir: &Path, re: &Regex, dirty: &mut bool) {
                if let Ok(entries) = fs::read_dir(dir) {
                    for e in entries.flatten() {
                        let p = e.path();
                        if p.is_dir() {
                            walk_r6(&p, re, dirty);
                        } else if p.file_name().and_then(|n| n.to_str()) == Some("GameSettings.ini") {
                            if let Ok(txt) = fs::read_to_string(&p) {
                                if re.is_match(&txt) {
                                    *dirty = true;
                                }
                            }
                        }
                    }
                }
            }
            walk_r6(&root, &re, &mut dirty);
            let ok = !dirty;
            let note = if !ok {
                "R6 GameSettings.ini still has VSync, MotionBlur, or LensEffects enabled.".into()
            } else {
                String::new()
            };
            (true, ok, note)
        }
        _ => (true, true, String::new()),
    }
}

/// Parallelized Native Rust + Win32 audit across all 24 settings.
pub fn run_system_audit(game_id: &str) -> Result<SystemAuditResponse, String> {
    let profile = get_game_profile(game_id);
    let primary_exe = profile
        .executables
        .first()
        .cloned()
        .unwrap_or_else(|| "VALORANT-Win64-Shipping.exe".into());
    let is_admin = is_elevated();

    let def_match = match profile.id.as_str() {
        "cs2" => "Counter-Strike Global Offensive",
        "fortnite" => "Fortnite",
        "apex" => "Apex",
        "r6" => "Rainbow Six",
        "all" => "Riot Games|VALORANT|Counter-Strike|Fortnite|Apex|Rainbow Six",
        _ => "Riot Games|VALORANT",
    };

    // Native Win32 & registry GPU detection (<1 ms) so non-NVIDIA PCs skip nvidia-smi completely
    let is_laptop = detect_laptop_native();
    let (resolution, refresh_rate, max_refresh_rate) = detect_display_native();
    let gpu_det = crate::gpu3d::detect_gpu_driver();
    let has_nvidia = gpu_det.detected_vendor == "nvidia"
        || gpu_det.gpus.iter().any(|g| g.vendor == "nvidia");

    let (nvsmi_res, power_res, wmi_probe) = std::thread::scope(|s| {
        let h_nv_temp = s.spawn(move || {
            if has_nvidia {
                run_cmd("nvidia-smi", &["--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"])
            } else {
                crate::util::CmdResult { stdout: String::new(), stderr: String::new(), code: 0 }
            }
        });
        let h_nv_bar = s.spawn(move || {
            if has_nvidia {
                run_cmd("nvidia-smi", &["-q", "-d", "MEMORY"])
            } else {
                crate::util::CmdResult { stdout: String::new(), stderr: String::new(), code: 0 }
            }
        });

        let h_pwr_act = s.spawn(|| run_cmd("powercfg.exe", &["/getactivescheme"]));
        let h_pwr_usb = s.spawn(|| {
            run_cmd("powercfg.exe", &["/query", "SCHEME_CURRENT", "2a737441-1930-4402-8d77-b2bebba308a3", "48e6b7a6-50f5-4782-a5d4-53bb8f07e226"])
        });
        let h_pwr_pcie = s.spawn(|| {
            run_cmd("powercfg.exe", &["/query", "SCHEME_CURRENT", "501a4d13-42af-4429-9fd1-a8218c268e20", "ee12f906-d277-404b-b6da-e5fa1a576df5"])
        });

        let h_wmi = s.spawn(move || {
            let ps = format!(
                r#"
                $ErrorActionPreference = 'SilentlyContinue'
                $rams = @(Get-CimInstance Win32_PhysicalMemory)
                $ramSpeed = ($rams | Measure-Object -Property ConfiguredClockSpeed -Maximum).Maximum
                if (-not $ramSpeed) {{ $ramSpeed = ($rams | Measure-Object -Property Speed -Maximum).Maximum }}
                $usbCount = @(Get-CimInstance -Namespace root\wmi -ClassName MSPower_DeviceEnable | Where-Object {{ $_.InstanceName -match 'USB|HID' -and $_.Enable -eq $true }}).Count
                $nic = Get-NetAdapter | Where-Object {{ $_.Status -eq 'Up' -and $_.PhysicalMediaType -notmatch '802\.11|Wireless' }} | Select-Object -First 1
                $nicCount = 0
                $nicName = if ($nic) {{ $nic.Name }} else {{ 'None (Wi-Fi)' }}
                if ($nic) {{
                  $nicCount = @(Get-NetAdapterAdvancedProperty -Name $nic.Name | Where-Object {{
                    $_.DisplayName -match 'Energy Efficient|Advanced EEE|Green Ethernet|Flow Control|Interrupt Moderation' -and $_.DisplayValue -notmatch 'Disabled'
                  }}).Count
                }}
                $wifiSpikeCount = 0
                $wNic = Get-NetAdapter | Where-Object {{ $_.Status -eq 'Up' -and $_.PhysicalMediaType -match '802\.11|Wireless' }} | Select-Object -First 1
                if ($wNic) {{
                  if (-not $nic) {{ $nicName = "$($wNic.Name) (Wi-Fi)" }}
                  $wifiSpikeCount = @(Get-NetAdapterAdvancedProperty -Name $wNic.Name | Where-Object {{
                    $_.DisplayName -eq 'Packet Coalescing' -and $_.DisplayValue -notmatch 'Disabled'
                  }}).Count
                }}
                $dg = Get-CimInstance -ClassName Win32_DeviceGuard -Namespace root\Microsoft\Windows\DeviceGuard
                $vbs = if ($dg) {{ [int]$dg.VirtualizationBasedSecurityStatus }} else {{ 0 }}
                $hvci = [bool]($dg -and ($dg.SecurityServicesRunning -contains 2))
                $defOk = $true
                $dynTickOff = $true
                if ({is_admin_ps}) {{
                  $excl = @((Get-MpPreference).ExclusionPath)
                  $defOk = ($excl | Where-Object {{ $_ -match '{def_match}' }}).Count -gt 0
                  $bcd = (bcdedit /enum '{{current}}' 2>$null) -join "`n"
                  $dynTickOff = [bool]($bcd -match 'disabledynamictick\s+Yes')
                }}
                [PSCustomObject]@{{
                  ramSticks = $rams.Count
                  ramSpeedMhz = [int]$ramSpeed
                  usbSavingCount = $usbCount
                  nicName = $nicName
                  nicEnabledCount = $nicCount
                  wifiSpikeCount = $wifiSpikeCount
                  vbsStatus = $vbs
                  hvciRunning = $hvci
                  defOk = $defOk
                  dynTickOff = $dynTickOff
                }} | ConvertTo-Json -Compress
                "#,
                is_admin_ps = if is_admin { "$true" } else { "$false" },
                def_match = def_match
            );
            let r = run_ps(&ps);
            serde_json::from_str::<WmiProbe>(&r.stdout).unwrap_or_default()
        });

        (
            (h_nv_temp.join().unwrap(), h_nv_bar.join().unwrap()),
            (h_pwr_act.join().unwrap(), h_pwr_usb.join().unwrap(), h_pwr_pcie.join().unwrap()),
            h_wmi.join().unwrap(),
        )
    });

    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, false);

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let cpu_reg = hklm.open_subkey(r"HARDWARE\Description\System\CentralProcessor\0").ok();
    let cpu_name = cpu_reg
        .as_ref()
        .and_then(|k| k.get_value::<String, _>("ProcessorNameString").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Processor".into());
    let cpu_base_mhz = cpu_reg
        .as_ref()
        .and_then(|k| k.get_value::<u32, _>("~MHz").ok())
        .map(|m| m as u64)
        .unwrap_or(3000);
    let cpu_threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(8);
    let cpu_cores = sys.physical_core_count().unwrap_or(cpu_threads / 2).max(1);

    let bios_reg = hklm.open_subkey(r"HARDWARE\Description\System\BIOS").ok();
    let board_vendor = bios_reg
        .as_ref()
        .and_then(|k| k.get_value::<String, _>("BaseBoardManufacturer").ok())
        .unwrap_or_default()
        .trim()
        .to_string();
    let board_model = bios_reg
        .as_ref()
        .and_then(|k| k.get_value::<String, _>("BaseBoardProduct").ok())
        .unwrap_or_default()
        .trim()
        .to_string();
    let bios_version = bios_reg
        .as_ref()
        .and_then(|k| k.get_value::<String, _>("BIOSVersion").ok())
        .unwrap_or_default()
        .trim()
        .to_string();

    let os_reg = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").ok();
    let os_build = os_reg
        .as_ref()
        .and_then(|k| k.get_value::<String, _>("CurrentBuildNumber").ok())
        .unwrap_or_default();
    let raw_caption = os_reg
        .as_ref()
        .and_then(|k| k.get_value::<String, _>("ProductName").ok())
        .unwrap_or_else(|| "Windows".into());
    let os_caption = if os_build.parse::<u32>().unwrap_or(0) >= 22000 {
        raw_caption.replace("Windows 10", "Windows 11")
    } else {
        raw_caption
    };

    let ram_total_gb = round1(sys.total_memory() as f64 / 1_073_741_824.0);
    let ram_free_gb = round1(sys.available_memory() as f64 / 1_073_741_824.0);

    let mut nv_overlay_running = false;
    let mut mem_comp_proc_running = false;
    for proc_ in sys.processes().values() {
        let n = proc_.name().to_string_lossy().to_ascii_lowercase();
        if n.starts_with("nvidia overlay") || n.starts_with("presentmon_x64") {
            nv_overlay_running = true;
        } else if n == "memory compression" {
            mem_comp_proc_running = true;
        }
    }
    let mem_comp_off = !mem_comp_proc_running;

    // 1. CPU & power checks
    let mmcss_ok = (|| -> bool {
        let Ok(mmcss) = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile") else { return false };
        let Ok(games) = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games") else { return false };
        let Ok(prio) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\PriorityControl") else { return false };
        let sr: u32 = mmcss.get_value("SystemResponsiveness").unwrap_or(20);
        let gp: u32 = games.get_value("Priority").unwrap_or(2);
        let sc: String = games.get_value("Scheduling Category").unwrap_or_default();
        let w32: u32 = prio.get_value("Win32PrioritySeparation").unwrap_or(2);
        sr == 0 && gp >= 6 && sc.eq_ignore_ascii_case("High") && w32 == 0x26
    })();

    let kernel_ok = {
        let gtr = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel")
            .and_then(|k| k.get_value::<u32, _>("GlobalTimerResolutionRequests"))
            .unwrap_or(0);
        let pth = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling")
            .and_then(|k| k.get_value::<u32, _>("PowerThrottlingOff"))
            .unwrap_or(0);
        gtr == 1 && pth == 1 && (is_laptop || !is_admin || wmi_probe.dyn_tick_off)
    };

    let active_power_plan = Regex::new(r"\(([^)]+)\)")
        .ok()
        .and_then(|re| re.captures(&power_res.0.stdout))
        .map(|c| c[1].to_string())
        .unwrap_or_else(|| "Balanced".into());
    let active_plan_lower = active_power_plan.to_ascii_lowercase();
    let is_high_or_ult_plan = active_plan_lower.contains("ultimate")
        || active_plan_lower.contains("high performance")
        || power_res.0.stdout.to_ascii_lowercase().contains("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c");
    let usb_suspend_off = power_res.1.stdout.lines().any(|l| l.contains("Current AC") && l.contains("0x00000000"));
    let pcie_off = power_res.2.stdout.lines().any(|l| l.contains("Current AC") && l.contains("0x00000000"));
    let power_plan_ok = is_high_or_ult_plan && usb_suspend_off && pcie_off;

    // 2. Input & USB checks
    let raw_mouse_ok = {
        if let Ok(mk) = hkcu.open_subkey(r"Control Panel\Mouse") {
            let ms: String = mk.get_value("MouseSpeed").unwrap_or_else(|_| "1".into());
            let t1: String = mk.get_value("MouseThreshold1").unwrap_or_else(|_| "6".into());
            let t2: String = mk.get_value("MouseThreshold2").unwrap_or_else(|_| "10".into());
            ms == "0" && t1 == "0" && t2 == "0"
        } else {
            false
        }
    };

    let hid_queue_ok = {
        let mou_ok = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Services\mouclass\Parameters")
            .ok()
            .map(|k| {
                let mq = k.get_value::<u32, _>("MouseDataQueueSize").unwrap_or(100);
                let has_cmp = k.get_value::<u32, _>("ConnectMultiplePorts").is_ok();
                let has_base = k.get_value::<String, _>("MouseDeviceBaseName").is_ok();
                (128..=256).contains(&mq) && has_cmp && has_base
            })
            .unwrap_or(false);
        let kbd_ok = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Services\kbdclass\Parameters")
            .ok()
            .map(|k| {
                let kq = k.get_value::<u32, _>("KeyboardDataQueueSize").unwrap_or(100);
                let has_cmp = k.get_value::<u32, _>("ConnectMultiplePorts").is_ok();
                let has_base = k.get_value::<String, _>("KeyboardDeviceBaseName").is_ok();
                (100..=160).contains(&kq) && has_cmp && has_base
            })
            .unwrap_or(false);
        mou_ok && kbd_ok
    };

    let access_hotkeys_ok = {
        let sk = hkcu
            .open_subkey(r"Control Panel\Accessibility\StickyKeys")
            .and_then(|k| k.get_value::<String, _>("Flags"))
            .unwrap_or_default();
        let fk = hkcu
            .open_subkey(r"Control Panel\Accessibility\Keyboard Response")
            .and_then(|k| k.get_value::<String, _>("Flags"))
            .unwrap_or_default();
        sk == "506" && fk == "122"
    };

    // 3. Hardware & network checks
    let tcp_nodelay_ok = {
        let qos = hklm
            .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\Psched")
            .and_then(|k| k.get_value::<u32, _>("NonBestEffortLimit"))
            .ok();
        let mut any_if = false;
        if let Ok(ifs) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces") {
            for sub in ifs.enum_keys().flatten() {
                if let Ok(ik) = ifs.open_subkey(&sub) {
                    let nd: u32 = ik.get_value("TCPNoDelay").unwrap_or(0);
                    let af: u32 = ik.get_value("TcpAckFrequency").unwrap_or(0);
                    if nd == 1 && af == 1 {
                        any_if = true;
                        break;
                    }
                }
            }
        }
        qos == Some(0) && any_if
    };

    let wifi_marker = hklm
        .open_subkey(r"SOFTWARE\BareFrame")
        .and_then(|k| k.get_value::<u32, _>("WifiAntiSpike"))
        .unwrap_or(0)
        == 1;
    let wifi_antispike_ok = wifi_marker || (wmi_probe.wifi_spike_count == 0 && !wmi_probe.nic_name.contains("(Wi-Fi)"));

    let nvme_storage_ok = {
        let fs_key = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\FileSystem").ok();
        let n83 = fs_key
            .as_ref()
            .and_then(|k| k.get_value::<u32, _>("NtfsDisable8dot3NameCreation").ok())
            .unwrap_or(2);
        let nenc = fs_key
            .as_ref()
            .and_then(|k| k.get_value::<u32, _>("NtfsDisableEncryption").ok())
            .unwrap_or(0);
        n83 == 1 && nenc == 1
    };

    // 4. Game & graphics checks
    let mut gpu_msi_ok = false;
    let mut gpu_high_prio = false;
    if let Ok(pci) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Enum\PCI") {
        for dev in pci.enum_keys().flatten() {
            let upper = dev.to_ascii_uppercase();
            if upper.starts_with("VEN_10DE") || upper.starts_with("VEN_1002") {
                if let Ok(dk) = pci.open_subkey(&dev) {
                    for inst in dk.enum_keys().flatten() {
                        if let Ok(ik) = dk.open_subkey(&inst) {
                            let cls: String = ik.get_value("Class").unwrap_or_default();
                            let svc: String = ik.get_value("Service").unwrap_or_default();
                            let is_gpu_or_audio = cls.eq_ignore_ascii_case("Display")
                                || cls.eq_ignore_ascii_case("MEDIA")
                                || matches!(
                                    svc.to_ascii_lowercase().as_str(),
                                    "nvlddmkm" | "amdkmdag" | "amdkmdap" | "amdwddmg" | "hdaudbus"
                                );
                            if !is_gpu_or_audio {
                                continue;
                            }
                            if let Ok(mk) = ik.open_subkey(r"Device Parameters\Interrupt Management\MessageSignaledInterruptProperties") {
                                if mk.get_value::<u32, _>("MSISupported").unwrap_or(0) == 1 {
                                    gpu_msi_ok = true;
                                }
                            }
                            if let Ok(ak) = ik.open_subkey(r"Device Parameters\Interrupt Management\Affinity Policy") {
                                if ak.get_value::<u32, _>("DevicePriority").unwrap_or(0) == 3 {
                                    gpu_high_prio = true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let hags_flip_ok = {
        let hags = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers")
            .and_then(|k| k.get_value::<u32, _>("HwSchMode"))
            .unwrap_or(0);
        let dx_str = hkcu
            .open_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences")
            .and_then(|k| k.get_value::<String, _>("DirectXUserGlobalSettings"))
            .unwrap_or_default();
        hags == 2 && dx_str.contains("SwapEffectUpgradeEnable=1")
    };

    let gm: Option<u32> = hkcu.open_subkey(r"Software\Microsoft\GameBar").ok().and_then(|k| k.get_value("AutoGameModeEnabled").ok());
    let gdvr: Option<u32> = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\GameDVR").ok().and_then(|k| k.get_value("AppCaptureEnabled").ok());
    let bg_off: u32 = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications").ok().and_then(|k| k.get_value("GlobalUserDisabled").ok()).unwrap_or(0);
    let ifeo_path = format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\{}\PerfOptions", primary_exe);
    let ifeo: u32 = hklm.open_subkey(&ifeo_path).ok().and_then(|k| k.get_value("CpuPriorityClass").ok()).unwrap_or(0);
    let user_gaming_ok = gm.unwrap_or(1) == 1 && gdvr.unwrap_or(0) == 0 && bg_off == 1 && ifeo == 3;

    let sp_rec_off = hkcu
        .open_subkey(r"Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS")
        .ok()
        .and_then(|k| k.get_raw_value("RecEnabled").ok())
        .map(|v| v.bytes.first().copied().unwrap_or(0) == 0)
        .unwrap_or(true);

    let mpo_off = hklm
        .open_subkey(r"SOFTWARE\Microsoft\Windows\Dwm")
        .and_then(|k| k.get_value::<u32, _>("OverlayTestMode"))
        .map(|v| v == 5)
        .unwrap_or(false);

    let nvidia_pstate_locked = {
        let mut locked = false;
        if let Ok(cls) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}") {
            for sub in cls.enum_keys().flatten() {
                if sub.len() == 4 && sub.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(ak) = cls.open_subkey(&sub) {
                        let pnp: String = ak.get_value("MatchingDeviceId").unwrap_or_default();
                        if pnp.to_ascii_uppercase().contains("VEN_10DE")
                            && ak.get_value::<u32, _>("DisableDynamicPstate").unwrap_or(0) == 1
                        {
                            locked = true;
                            break;
                        }
                    }
                }
            }
        }
        locked
    };

    // 5. Windows debloat checks
    let edge_bloat_ok = {
        let ek = hklm.open_subkey(r"SOFTWARE\Policies\Microsoft\Edge").ok();
        let sb = ek.as_ref().and_then(|k| k.get_value::<u32, _>("StartupBoostEnabled").ok());
        let bm = ek.as_ref().and_then(|k| k.get_value::<u32, _>("BackgroundModeEnabled").ok());
        sb == Some(0) && bm == Some(0)
    };

    let win11_debloat_ok = {
        let w = hklm
            .open_subkey(r"SOFTWARE\Policies\Microsoft\Dsh")
            .and_then(|k| k.get_value::<u32, _>("AllowNewsAndInterests"))
            .ok();
        let copilot = hkcu
            .open_subkey(r"Software\Policies\Microsoft\Windows\WindowsCopilot")
            .and_then(|k| k.get_value::<u32, _>("TurnOffWindowsCopilot"))
            .ok();
        let bs = hkcu
            .open_subkey(r"Software\Policies\Microsoft\Windows\Explorer")
            .and_then(|k| k.get_value::<u32, _>("DisableSearchBoxSuggestions"))
            .ok();
        (w == Some(0) || copilot == Some(1)) && bs == Some(1)
    };

    let extra_services_ok = service_start_label(&hklm, "MapsBroker") == "Disabled"
        && service_start_label(&hklm, "wisvc") == "Disabled";

    // 6. Memory & security checks
    let sys_main = service_start_label(&hklm, "SysMain");
    let diag_track = service_start_label(&hklm, "DiagTrack");
    let services_ok = sys_main == "Disabled" && diag_track == "Disabled" && (ram_total_gb < 16.0 || mem_comp_off);

    let gpu_temp_c = nvsmi_res.0.stdout.lines().next().and_then(|s| s.trim().parse::<i64>().ok());
    let rebar_mb = Regex::new(r"BAR1 Memory Usage[\s\S]{0,120}?Total\s*:\s*(\d+)\s*MiB")
        .ok()
        .and_then(|re| re.captures(&nvsmi_res.1.stdout))
        .and_then(|c| c[1].parse::<u64>().ok())
        .unwrap_or(0);

    let (game_installed, game_config_ok, game_config_note) = check_game_config_native(&profile.id);
    let def_ok = if is_admin { wmi_probe.def_ok } else { mmcss_ok && kernel_ok };

    // Deeper low-level checks (<0.1 ms native registry reads)
    let cpu_idle_ok = is_laptop
        || hklm
            .open_subkey(r"SOFTWARE\BareFrame")
            .and_then(|k| k.get_value::<u32, _>("CpuIdleTuned"))
            .unwrap_or(0)
            == 1;

    let audio_mmcss_ok = (|| -> bool {
        let Ok(aud) = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Audio") else {
            return false;
        };
        let sc: String = aud.get_value("Scheduling Category").unwrap_or_default();
        let sfio: String = aud.get_value("SFIO Priority").unwrap_or_default();
        sc.eq_ignore_ascii_case("High") && sfio.eq_ignore_ascii_case("High")
    })();

    let csrss_prio_ok = hklm
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\csrss.exe\PerfOptions")
        .and_then(|k| k.get_value::<u32, _>("CpuPriorityClass"))
        .unwrap_or(0)
        == 4;

    let dxgkrnl_lat_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers\Power")
        .and_then(|k| k.get_value::<u32, _>("MonitorLatencyTolerance"))
        .unwrap_or(0)
        == 1;

    let net_routing_ok = {
        let pmtu = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters")
            .and_then(|k| k.get_value::<u32, _>("EnablePMTUDiscovery"))
            .unwrap_or(0);
        let neg_ttl = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters")
            .and_then(|k| k.get_value::<u32, _>("MaxNegativeCacheTtl"))
            .ok();
        pmtu == 1 && neg_ttl == Some(0)
    };

    let pc_network_stack_ok = {
        let fast_send = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Services\AFD\Parameters")
            .and_then(|k| k.get_value::<u32, _>("FastSendDatagramThreshold"))
            .unwrap_or(0);
        let llmnr = hklm
            .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient")
            .and_then(|k| k.get_value::<u32, _>("EnableMulticast"))
            .ok();
        fast_send >= 1500 && llmnr == Some(0)
    };

    let game_qos_dscp_ok = {
        let mut found = false;
        if let Ok(qos) = hklm.open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\QoS") {
            for sub in qos.enum_keys().flatten() {
                if sub.starts_with("BareFrame_QoS_") {
                    found = true;
                    break;
                }
            }
        }
        found
    };

    let bandwidth_spike_guard_ok = {
        let do_bw = hklm
            .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization")
            .and_then(|k| k.get_value::<u32, _>("DOMaxBackgroundDownloadBandwidth"))
            .unwrap_or(0);
        let bits_bw = hklm
            .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\BITS")
            .and_then(|k| k.get_value::<u32, _>("EnableBITSMaxBandwidth"))
            .unwrap_or(0);
        do_bw > 0 && bits_bw == 1
    };

    let gpu_high_perf_pin_ok = hkcu
        .open_subkey(r"System\GameConfigStore")
        .and_then(|k| k.get_value::<u32, _>("GameDVR_FSEBehaviorMode"))
        .unwrap_or(0)
        == 2;

    let bf_reg = hklm.open_subkey(r"SOFTWARE\BareFrame").ok();
    let cpu_pcore_pin_ok = bf_reg
        .as_ref()
        .and_then(|k| k.get_value::<u32, _>("CpuPCorePin").ok())
        .unwrap_or(0)
        == 1;
    let audio_apo_disable_ok = bf_reg
        .as_ref()
        .and_then(|k| k.get_value::<u32, _>("AudioApoDisabled").ok())
        .unwrap_or(0)
        == 1;
    let nvidia_app_filters_ok = bf_reg
        .as_ref()
        .and_then(|k| k.get_value::<u32, _>("NvidiaAppFiltersOff").ok())
        .unwrap_or(0)
        == 1
        || hkcu
            .open_subkey(r"SOFTWARE\NVIDIA Corporation\Global\FTS")
            .and_then(|k| k.get_value::<u32, _>("EnableRID44231"))
            .map(|v| v == 0)
            .unwrap_or(false);
    let nvidia_shader_cache_ok = hklm
        .open_subkey(r"SOFTWARE\NVIDIA Corporation\Global\NVTweak")
        .and_then(|k| k.get_value::<u32, _>("ShaderCacheSize"))
        .map(|v| v >= 10240)
        .unwrap_or(false);
    let vrr_autohdr_opt_ok = hkcu
        .open_subkey(r"SOFTWARE\Microsoft\DirectX\UserGpuPreferences")
        .and_then(|k| k.get_value::<String, _>("DirectXUserGlobalSettings"))
        .map(|s| s.contains("VRROptimizeEnable=1") && s.contains("AutoHDREnable=0"))
        .unwrap_or(false);
    let app_hw_accel_guard_ok = bf_reg
        .as_ref()
        .and_then(|k| k.get_value::<u32, _>("AppHwAccelGuard").ok())
        .unwrap_or(0)
        == 1;
    let fast_startup_off_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Power")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("HiberbootEnabled").ok())
        .unwrap_or(1)
        == 0;
    let game_focus_dnd_ok = hkcu
        .open_subkey(r"System\GameConfigStore")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("GameDVR_DXGIHonorFSEWindowsCompatible").ok())
        .unwrap_or(0)
        == 1
        && hkcu
            .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("HistoricalCaptureEnabled").ok())
            .unwrap_or(1)
            == 0;
    let gamedvr_policy_off_ok = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\GameDVR")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("AllowGameDVR").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let amd_ulps_off_ok = {
        let mut any_ulps_on = false;
        if let Ok(cls) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}") {
            for sub_name in cls.enum_keys().flatten() {
                if sub_name.len() == 4 && sub_name.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(sk) = cls.open_subkey(&sub_name) {
                        if sk.get_value::<u32, _>("EnableUlps").ok() == Some(1) {
                            any_ulps_on = true;
                        }
                    }
                }
            }
        }
        !any_ulps_on
    };
    let bg_maintenance_off_ok = hklm
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\Maintenance")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("MaintenanceDisabled").ok())
        .unwrap_or(0)
        == 1;
    let search_indexing_off_ok = service_start_label(&hklm, "WSearch") == "Disabled";

    // 10 additional safe optimization checks
    let monitor_max_refresh_ok = refresh_rate >= max_refresh_rate;
    let mouse_polling_stability_ok = hklm
        .open_subkey(r"SOFTWARE\BareFrame")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("UsbPollingStability").ok())
        .unwrap_or(0)
        == 1;
    let keyboard_repeat_rate_ok = hkcu
        .open_subkey(r"Control Panel\Keyboard")
        .ok()
        .map(|k| {
            let d: String = k.get_value("KeyboardDelay").unwrap_or_else(|_| "1".into());
            let s: String = k.get_value("KeyboardSpeed").unwrap_or_else(|_| "31".into());
            d == "0" && s == "31"
        })
        .unwrap_or(false);
    let disable_pointer_trails_snap_ok = hkcu
        .open_subkey(r"Control Panel\Mouse")
        .ok()
        .map(|k| {
            let snap: String = k.get_value("SnapToDefaultButton").unwrap_or_else(|_| "0".into());
            let trails: String = k.get_value("MouseTrails").unwrap_or_else(|_| "0".into());
            snap == "0" && trails == "0"
        })
        .unwrap_or(true);
    let win_visual_fx_perf_ok = {
        let transp_off = hkcu
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("EnableTransparency").ok())
            .unwrap_or(1)
            == 0;
        let min_anim_off = hkcu
            .open_subkey(r"Control Panel\Desktop\WindowMetrics")
            .ok()
            .and_then(|k| k.get_value::<String, _>("MinAnimate").ok())
            .unwrap_or_else(|| "1".into())
            == "0";
        transp_off && min_anim_off
    };
    let win_hibernation_off_ok = {
        let hib_off = hklm
            .open_subkey(r"SYSTEM\CurrentControlSet\Control\Power")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("HibernateEnabled").ok())
            .map(|v| v == 0)
            .unwrap_or(false);
        let laptop_skip = hklm
            .open_subkey(r"SOFTWARE\BareFrame")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("LaptopHibernateSkipped").ok())
            .unwrap_or(0)
            == 1;
        hib_off || laptop_skip
    };
    let audio_ducking_off_ok = hkcu
        .open_subkey(r"Software\Microsoft\Multimedia\Audio")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("UserDuckingPreference").ok())
        .unwrap_or(2)
        == 3;
    let windows_update_active_hours_ok = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("NoAutoRebootWithLoggedOnUsers").ok())
        .unwrap_or(0)
        == 1;
    let bg_apps_policy_off_ok = {
        let user_off = hkcu
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("GlobalUserDisabled").ok())
            .unwrap_or(0)
            == 1;
        let pol_off = hklm
            .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("LetAppsRunInBackground").ok())
            .unwrap_or(0)
            == 2;
        user_off || pol_off
    };
    let win_feedback_wer_off_ok = {
        let wer_off = hklm
            .open_subkey(r"SOFTWARE\Microsoft\Windows\Windows Error Reporting")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("DontShowUI").ok())
            .unwrap_or(0)
            == 1;
        let siuf_off = hkcu
            .open_subkey(r"Software\Microsoft\Siuf\Rules")
            .ok()
            .and_then(|k| k.get_value::<u32, _>("NumberOfSIUFInPeriod").ok())
            .map(|v| v == 0)
            .unwrap_or(false);
        wer_off && siuf_off
    };

    // 30 additional safe optimization checks (v0.2.13)
    let bf_reg_flag = |name: &str| -> bool {
        hklm.open_subkey(r"SOFTWARE\BareFrame")
            .ok()
            .and_then(|k| k.get_value::<u32, _>(name).ok())
            .unwrap_or(0)
            == 1
    };
    let power_away_mode_off_ok = bf_reg_flag("PowerAwayModeOff");
    let cpu_turbo_boost_ac_ok = bf_reg_flag("CpuTurboBoostAc");
    let win_shutdown_speed_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control")
        .ok()
        .and_then(|k| k.get_value::<String, _>("WaitToKillServiceTimeout").ok())
        .and_then(|s| s.trim().parse::<u32>().ok())
        .map(|v| v <= 2000)
        .unwrap_or(false);
    let pcie_aspm_ac_off_ok = bf_reg_flag("PcieAspmOff");
    let usb_hub_idle_off_ok = bf_reg_flag("UsbHubIdleOff");
    let mouse_hover_delay_zero_ok = hkcu
        .open_subkey(r"Control Panel\Desktop")
        .ok()
        .and_then(|k| k.get_value::<String, _>("MenuShowDelay").ok())
        .map(|s| s.trim() == "0")
        .unwrap_or(false);
    let mouse_aero_shake_off_ok = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("DisallowShaking").ok())
        .unwrap_or(0)
        == 1;
    let gamepad_bar_button_off_ok = hkcu
        .open_subkey(r"Software\Microsoft\GameBar")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("UseNexusForGameBarEnabled").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let touch_ink_workspace_off_ok = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\WindowsInkWorkspace")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("AllowWindowsInkWorkspace").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let dns_negative_cache_off_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("MaxNegativeCacheTtl").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let network_offload_rsc_opt_ok = bf_reg_flag("NetRscOff");
    let smb_bandwidth_throttling_off_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\LanmanWorkstation\Parameters")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("DisableBandwidthThrottling").ok())
        .unwrap_or(0)
        == 1;
    let ipv4_prefer_over_ipv6_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("DisableComponents").ok())
        .map(|v| (v & 0x20) != 0)
        .unwrap_or(false);
    let storage_ntfs_mft_zone_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\FileSystem")
        .ok()
        .map(|k| {
            k.get_value::<u32, _>("NtfsMftZoneReservation").unwrap_or(1) >= 2
                && k.get_value::<u32, _>("NtfsDisableCompression").unwrap_or(0) == 1
        })
        .unwrap_or(false);
    let audio_system_sounds_mute_ok = hkcu
        .open_subkey(r"AppEvents\Schemes")
        .ok()
        .and_then(|k| k.get_value::<String, _>("").ok())
        .map(|s| s.eq_ignore_ascii_case(".None"))
        .unwrap_or(false);
    let dwm_smooth_scroll_off_ok = hkcu
        .open_subkey(r"Control Panel\Desktop")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("SmoothScroll").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let game_bar_tips_off_ok = hkcu
        .open_subkey(r"Software\Microsoft\GameBar")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("ShowStartupPanel").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let wallpaper_slideshow_off_ok = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("RotatingLockScreenEnabled").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let icm_auto_calibration_off_ok = hklm
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\Calibration")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("CalibrationManagementEnabled").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let telemetry_policy_min_ok = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("AllowTelemetry").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let win_tips_suggestions_off_ok = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager")
        .ok()
        .map(|k| {
            k.get_value::<u32, _>("SystemPaneSuggestionsEnabled").unwrap_or(1) == 0
                && k.get_value::<u32, _>("SilentInstalledAppsEnabled").unwrap_or(1) == 0
        })
        .unwrap_or(false);
    let start_bing_search_off_ok = hkcu
        .open_subkey(r"Software\Policies\Microsoft\Windows\Explorer")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("DisableSearchBoxSuggestions").ok())
        .unwrap_or(0)
        == 1;
    let activity_history_timeline_off_ok = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\System")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("EnableActivityFeed").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let advertising_id_off_ok = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("DisabledByGroupPolicy").ok())
        .unwrap_or(0)
        == 1;
    let location_tracking_off_ok = hklm
        .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location")
        .ok()
        .and_then(|k| k.get_value::<String, _>("Value").ok())
        .map(|s| s.eq_ignore_ascii_case("Deny"))
        .unwrap_or(false);
    let clipboard_cloud_sync_off_ok = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\System")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("AllowCrossDeviceClipboard").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let consumer_features_off_ok = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows\CloudContent")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("DisableWindowsConsumerFeatures").ok())
        .unwrap_or(0)
        == 1;
    let prefetch_ssd_clean_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("EnablePrefetcher").ok())
        .map(|v| v == 0)
        .unwrap_or(false);
    let large_system_cache_off_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("LargeSystemCache").ok())
        .map(|v| v == 0)
        .unwrap_or(true);
    let crash_minidump_only_ok = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\CrashControl")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("CrashDumpEnabled").ok())
        .map(|v| v == 3)
        .unwrap_or(false);

    let status = AuditStatus {
        mmcss_scheduler: mmcss_ok,
        kernel_timer: kernel_ok,
        power_plan: power_plan_ok,
        cpu_idle_states: cpu_idle_ok,
        audio_mmcss_lowlat: audio_mmcss_ok,
        cpu_pcore_pin: cpu_pcore_pin_ok,
        fast_startup_off: fast_startup_off_ok,
        win_hibernation_off: win_hibernation_off_ok,
        power_away_mode_off: power_away_mode_off_ok,
        cpu_turbo_boost_ac: cpu_turbo_boost_ac_ok,
        win_shutdown_speed: win_shutdown_speed_ok,
        pcie_aspm_ac_off: pcie_aspm_ac_off_ok,
        usb_hub_idle_off: usb_hub_idle_off_ok,
        audio_apo_disable: audio_apo_disable_ok,
        audio_ducking_off: audio_ducking_off_ok,
        raw_mouse_input: raw_mouse_ok,
        hid_queue_size: hid_queue_ok,
        mouse_polling_stability: mouse_polling_stability_ok,
        keyboard_repeat_rate: keyboard_repeat_rate_ok,
        disable_pointer_trails_snap: disable_pointer_trails_snap_ok,
        mouse_hover_delay_zero: mouse_hover_delay_zero_ok,
        mouse_aero_shake_off: mouse_aero_shake_off_ok,
        gamepad_bar_button_off: gamepad_bar_button_off_ok,
        touch_ink_workspace_off: touch_ink_workspace_off_ok,
        csrss_priority: csrss_prio_ok,
        accessibility_hotkeys: access_hotkeys_ok,
        usb_power: wmi_probe.usb_saving_count == 0,
        ethernet_latency: wmi_probe.nic_enabled_count == 0,
        tcp_nodelay: tcp_nodelay_ok,
        wifi_antispike: wifi_antispike_ok,
        net_routing_opt: net_routing_ok,
        pc_network_stack: pc_network_stack_ok,
        game_qos_dscp: game_qos_dscp_ok,
        bandwidth_spike_guard: bandwidth_spike_guard_ok,
        nvme_storage: nvme_storage_ok,
        dns_negative_cache_off: dns_negative_cache_off_ok,
        network_offload_rsc_opt: network_offload_rsc_opt_ok,
        smb_bandwidth_throttling_off: smb_bandwidth_throttling_off_ok,
        ipv4_prefer_over_ipv6: ipv4_prefer_over_ipv6_ok,
        storage_ntfs_mft_zone: storage_ntfs_mft_zone_ok,
        audio_system_sounds_mute: audio_system_sounds_mute_ok,
        gpu_msi: gpu_msi_ok && gpu_high_prio,
        gpu_high_perf_pin: gpu_high_perf_pin_ok,
        hags_flip_model: hags_flip_ok,
        dxgkrnl_frame_latency: dxgkrnl_lat_ok,
        user_gaming: user_gaming_ok,
        game_config: game_config_ok,
        nvidia_shadowplay: sp_rec_off && !nv_overlay_running,
        nvidia_app_filters: nvidia_app_filters_ok,
        nvidia_shader_cache: nvidia_shader_cache_ok,
        vrr_autohdr_opt: vrr_autohdr_opt_ok,
        monitor_max_refresh: monitor_max_refresh_ok,
        win_visual_fx_perf: win_visual_fx_perf_ok,
        dwm_smooth_scroll_off: dwm_smooth_scroll_off_ok,
        game_bar_tips_off: game_bar_tips_off_ok,
        wallpaper_slideshow_off: wallpaper_slideshow_off_ok,
        icm_auto_calibration_off: icm_auto_calibration_off_ok,
        telemetry_policy_min: telemetry_policy_min_ok,
        game_focus_dnd: game_focus_dnd_ok,
        gamedvr_policy_off: gamedvr_policy_off_ok,
        amd_ulps_off: amd_ulps_off_ok,
        mpo_toggle: mpo_off,
        nvidia_pstate: nvidia_pstate_locked,
        edge_webview_bloat: edge_bloat_ok,
        win11_ai_widgets: win11_debloat_ok,
        app_hw_accel_guard: app_hw_accel_guard_ok,
        bg_maintenance_off: bg_maintenance_off_ok,
        windows_update_active_hours: windows_update_active_hours_ok,
        bg_apps_policy_off: bg_apps_policy_off_ok,
        win_feedback_wer_off: win_feedback_wer_off_ok,
        win_tips_suggestions_off: win_tips_suggestions_off_ok,
        start_bing_search_off: start_bing_search_off_ok,
        activity_history_timeline_off: activity_history_timeline_off_ok,
        advertising_id_off: advertising_id_off_ok,
        location_tracking_off: location_tracking_off_ok,
        clipboard_cloud_sync_off: clipboard_cloud_sync_off_ok,
        consumer_features_off: consumer_features_off_ok,
        search_indexing_off: search_indexing_off_ok,
        extra_services: extra_services_ok,
        memory_services: services_ok,
        defender_exclusions: def_ok,
        prefetch_ssd_clean: prefetch_ssd_clean_ok,
        large_system_cache_off: large_system_cache_off_ok,
        crash_minidump_only: crash_minidump_only_ok,
        baremetal_vbs: wmi_probe.vbs_status == 0,
    };

    // Impact-weighted optimization score (0-100):
    // Grades by real FPS / 1% low / latency impact rather than linear tweak count.
    // High-impact core tweaks carry 5x weight, medium-impact carry 3x, low-impact polish carry 1x.
    let score: i32 = compute_weighted_score(&status, nv_overlay_running);

    let mut bottlenecks = Vec::new();
    if nv_overlay_running {
        bottlenecks.push(Bottleneck {
            severity: "HIGH".into(),
            title: "NVIDIA Overlay / Instant Replay active".into(),
            detail: "Always-on background capture adds render-queue latency and hurts 1% lows. Turn off NVIDIA Overlay in NVIDIA App → Settings.".into(),
        });
    }
    if wmi_probe.vbs_status == 2 {
        bottlenecks.push(Bottleneck {
            severity: "HIGH".into(),
            title: if wmi_probe.hvci_running {
                "Memory Integrity (HVCI) & VBS active".into()
            } else {
                "VBS hypervisor active".into()
            },
            detail: format!(
                "Windows is running inside a virtualized kernel, which can add hypervisor overhead in CPU-bound games. {}",
                profile.vbs_note
            ),
        });
    }
    if !status.raw_mouse_input || !status.hid_queue_size {
        bottlenecks.push(Bottleneck {
            severity: "HIGH".into(),
            title: "Windows pointer acceleration or 100-packet HID queue active".into(),
            detail: "Apply Input & USB settings for 1:1 linear mouse curves and a low-latency 32-packet mouse/keyboard ring buffer.".into(),
        });
    }
    if !status.mmcss_scheduler || !status.kernel_timer {
        bottlenecks.push(Bottleneck {
            severity: "MED".into(),
            title: "Default Windows thread scheduling & timers".into(),
            detail: "Windows reserves 20% multimedia CPU headroom and uses variable dynamic tick timers. Apply Performance settings.".into(),
        });
    }
    if !status.tcp_nodelay {
        bottlenecks.push(Bottleneck {
            severity: "MED".into(),
            title: "Nagle's TCP delayed-ACK bundling enabled".into(),
            detail: "Windows bundles small outbound packets by default. Apply TCP Nagle's algorithm & QoS reserve for immediate packet dispatch.".into(),
        });
    }
    if !status.hags_flip_model {
        bottlenecks.push(Bottleneck {
            severity: "MED".into(),
            title: "DirectX Windowed Flip Model or HAGS not enabled".into(),
            detail: "Enabling HAGS and SwapEffectUpgradeEnable=1 reduces borderless render queue latency.".into(),
        });
    }
    if !status.edge_webview_bloat || !status.win11_ai_widgets {
        bottlenecks.push(Bottleneck {
            severity: "LOW".into(),
            title: "Edge Startup Boost, Widgets, or Copilot background policies active".into(),
            detail: "Turning off Edge background respawn, Widgets WebView2, and Bing Start Search frees RAM and background CPU.".into(),
        });
    }
    if !status.memory_services {
        bottlenecks.push(Bottleneck {
            severity: "MED".into(),
            title: "Memory Compression or background telemetry active".into(),
            detail: format!(
                "SysMain ({}), DiagTrack ({}), or Memory Compression is using background CPU cycles.",
                sys_main, diag_track
            ),
        });
    }
    if wmi_probe.usb_saving_count > 0 {
        bottlenecks.push(Bottleneck {
            severity: "MED".into(),
            title: format!("{} USB/HID devices allow power saving", wmi_probe.usb_saving_count),
            detail: "Windows can suspend USB hubs, mice, and keyboards, causing high-polling micro-stutters.".into(),
        });
    }
    if !status.game_config && !game_config_note.is_empty() {
        bottlenecks.push(Bottleneck {
            severity: "MED".into(),
            title: format!("{} display config can be improved", profile.short_name),
            detail: game_config_note.clone(),
        });
    }
    if wmi_probe.ram_sticks == 1 {
        bottlenecks.push(Bottleneck {
            severity: "HIGH".into(),
            title: "Single-channel memory detected (1 DIMM)".into(),
            detail: "Single-channel RAM cuts memory bandwidth in half and limits CPU-bound FPS. Adding a matching second stick doubles bandwidth.".into(),
        });
    }

    let hardware = HardwareInfo {
        cpu_name,
        cpu_cores,
        cpu_threads,
        cpu_base_mhz,
        gpu_name: gpu_det.primary.name,
        gpu_driver: gpu_det.primary.driver_version,
        gpu_temp_c,
        refresh_rate,
        max_refresh_rate,
        resolution,
        rebar_mb,
        ram_total_gb,
        ram_free_gb,
        ram_sticks: wmi_probe.ram_sticks.max(1),
        ram_speed_mhz: wmi_probe.ram_speed_mhz,
        board_vendor,
        board_model,
        bios_version,
        os_caption,
        os_build,
        nic_name: if wmi_probe.nic_name.is_empty() { "None (Wi-Fi)".into() } else { wmi_probe.nic_name },
        active_power_plan,
    };

    let details = AuditDetails {
        usb_saving_count: wmi_probe.usb_saving_count,
        nic_enabled_count: wmi_probe.nic_enabled_count,
        vbs_status: wmi_probe.vbs_status,
        hvci_running: wmi_probe.hvci_running,
        nv_overlay_running,
        mem_comp_off,
        sys_main,
        diag_track,
        dyn_tick_off: wmi_probe.dyn_tick_off,
        game_config_note,
        gpu_msi_ok,
        gpu_high_prio,
    };

    Ok(SystemAuditResponse {
        game_id: profile.id,
        is_admin,
        is_laptop,
        game_installed,
        hardware,
        status,
        details,
        score: score as u32,
        bottlenecks,
    })
}

/// Computes an impact-weighted optimization score (0-100).
/// High-impact FPS/latency tweaks carry 5x weight, medium-impact carry 3x, low-impact polish carry 1x.
pub fn compute_weighted_score(status: &AuditStatus, nv_overlay_running: bool) -> i32 {
    let weighted_defaults: [(bool, i32); 80] = [
        // High-impact FPS, frame-pacing, input & network latency (weight = 5)
        (status.mmcss_scheduler, 5),
        (status.kernel_timer, 5),
        (status.power_plan, 5),
        (status.cpu_idle_states, 5),
        (status.cpu_pcore_pin, 5),
        (status.cpu_turbo_boost_ac, 5),
        (status.pcie_aspm_ac_off, 5),
        (status.raw_mouse_input, 5),
        (status.hid_queue_size, 5),
        (status.mouse_polling_stability, 5),
        (status.csrss_priority, 5),
        (status.gpu_msi, 5),
        (status.gpu_high_perf_pin, 5),
        (status.hags_flip_model, 5),
        (status.dxgkrnl_frame_latency, 5),
        (status.monitor_max_refresh, 5),
        (status.nvidia_shadowplay, 5),
        (status.nvidia_app_filters, 5),
        (status.nvidia_shader_cache, 5),
        (status.ethernet_latency, 5),
        (status.tcp_nodelay, 5),
        (status.net_routing_opt, 5),
        (status.pc_network_stack, 5),
        (status.game_qos_dscp, 5),
        (status.network_offload_rsc_opt, 5),
        // Medium-impact supporting optimizations (weight = 3)
        (status.audio_mmcss_lowlat, 3),
        (status.audio_apo_disable, 3),
        (status.audio_ducking_off, 3),
        (status.usb_power, 3),
        (status.usb_hub_idle_off, 3),
        (status.power_away_mode_off, 3),
        (status.keyboard_repeat_rate, 3),
        (status.gamepad_bar_button_off, 3),
        (status.wifi_antispike, 3),
        (status.bandwidth_spike_guard, 3),
        (status.dns_negative_cache_off, 3),
        (status.smb_bandwidth_throttling_off, 3),
        (status.ipv4_prefer_over_ipv6, 3),
        (status.nvme_storage, 3),
        (status.storage_ntfs_mft_zone, 3),
        (status.user_gaming, 3),
        (status.game_config, 3),
        (status.vrr_autohdr_opt, 3),
        (status.win_visual_fx_perf, 3),
        (status.game_bar_tips_off, 3),
        (status.telemetry_policy_min, 3),
        (status.app_hw_accel_guard, 3),
        (status.fast_startup_off, 3),
        (status.win_hibernation_off, 3),
        (status.game_focus_dnd, 3),
        (status.gamedvr_policy_off, 5),
        (status.amd_ulps_off, 3),
        (status.bg_maintenance_off, 3),
        (status.windows_update_active_hours, 3),
        (status.bg_apps_policy_off, 3),
        (status.win_tips_suggestions_off, 3),
        (status.start_bing_search_off, 3),
        (status.activity_history_timeline_off, 3),
        (status.consumer_features_off, 3),
        (status.memory_services, 3),
        (status.defender_exclusions, 3),
        (status.prefetch_ssd_clean, 3),
        (status.large_system_cache_off, 3),
        // Low-impact polish / debloat (weight = 1)
        (status.accessibility_hotkeys, 1),
        (status.disable_pointer_trails_snap, 1),
        (status.win_shutdown_speed, 1),
        (status.mouse_hover_delay_zero, 1),
        (status.mouse_aero_shake_off, 1),
        (status.touch_ink_workspace_off, 1),
        (status.audio_system_sounds_mute, 1),
        (status.dwm_smooth_scroll_off, 1),
        (status.wallpaper_slideshow_off, 1),
        (status.icm_auto_calibration_off, 1),
        (status.edge_webview_bloat, 1),
        (status.win11_ai_widgets, 1),
        (status.win_feedback_wer_off, 1),
        (status.advertising_id_off, 1),
        (status.location_tracking_off, 1),
        (status.clipboard_cloud_sync_off, 1),
        (status.crash_minidump_only, 1),
    ];

    let earned: i32 = weighted_defaults
        .iter()
        .filter(|(ok, _)| *ok)
        .map(|(_, w)| *w)
        .sum();
    let max_default: i32 = weighted_defaults.iter().map(|(_, w)| *w).sum();

    // Weighted default tweaks scale to 0..90; VBS (high impact optional) adds +10;
    // other optional tweaks add +2 bonus each, capped at 100.
    let mut score = if max_default > 0 {
        (earned * 90 + (max_default / 2)) / max_default
    } else {
        0
    };
    if status.baremetal_vbs {
        score += 10;
    }
    for opt in [status.mpo_toggle, status.nvidia_pstate, status.extra_services, status.search_indexing_off] {
        if opt {
            score += 2;
        }
    }
    score = score.min(100);
    if nv_overlay_running {
        score = (score - 8).max(0);
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_status() -> AuditStatus {
        AuditStatus {
            mmcss_scheduler: false,
            kernel_timer: false,
            power_plan: false,
            cpu_idle_states: false,
            audio_mmcss_lowlat: false,
            cpu_pcore_pin: false,
            fast_startup_off: false,
            win_hibernation_off: false,
            power_away_mode_off: false,
            cpu_turbo_boost_ac: false,
            win_shutdown_speed: false,
            pcie_aspm_ac_off: false,
            usb_hub_idle_off: false,
            audio_apo_disable: false,
            audio_ducking_off: false,
            raw_mouse_input: false,
            hid_queue_size: false,
            mouse_polling_stability: false,
            keyboard_repeat_rate: false,
            disable_pointer_trails_snap: false,
            mouse_hover_delay_zero: false,
            mouse_aero_shake_off: false,
            gamepad_bar_button_off: false,
            touch_ink_workspace_off: false,
            csrss_priority: false,
            accessibility_hotkeys: false,
            usb_power: false,
            ethernet_latency: false,
            tcp_nodelay: false,
            wifi_antispike: false,
            net_routing_opt: false,
            pc_network_stack: false,
            game_qos_dscp: false,
            bandwidth_spike_guard: false,
            nvme_storage: false,
            dns_negative_cache_off: false,
            network_offload_rsc_opt: false,
            smb_bandwidth_throttling_off: false,
            ipv4_prefer_over_ipv6: false,
            storage_ntfs_mft_zone: false,
            audio_system_sounds_mute: false,
            gpu_msi: false,
            gpu_high_perf_pin: false,
            hags_flip_model: false,
            dxgkrnl_frame_latency: false,
            user_gaming: false,
            game_config: false,
            nvidia_shadowplay: false,
            nvidia_app_filters: false,
            nvidia_shader_cache: false,
            vrr_autohdr_opt: false,
            monitor_max_refresh: false,
            win_visual_fx_perf: false,
            dwm_smooth_scroll_off: false,
            game_bar_tips_off: false,
            wallpaper_slideshow_off: false,
            icm_auto_calibration_off: false,
            telemetry_policy_min: false,
            game_focus_dnd: false,
            gamedvr_policy_off: false,
            amd_ulps_off: false,
            mpo_toggle: false,
            nvidia_pstate: false,
            edge_webview_bloat: false,
            win11_ai_widgets: false,
            app_hw_accel_guard: false,
            bg_maintenance_off: false,
            windows_update_active_hours: false,
            bg_apps_policy_off: false,
            win_feedback_wer_off: false,
            win_tips_suggestions_off: false,
            start_bing_search_off: false,
            activity_history_timeline_off: false,
            advertising_id_off: false,
            location_tracking_off: false,
            clipboard_cloud_sync_off: false,
            consumer_features_off: false,
            search_indexing_off: false,
            extra_services: false,
            memory_services: false,
            defender_exclusions: false,
            prefetch_ssd_clean: false,
            large_system_cache_off: false,
            crash_minidump_only: false,
            baremetal_vbs: false,
        }
    }

    #[test]
    fn high_impact_tweaks_outscore_same_count_of_low_impact_tweaks() {
        let mut high = empty_status();
        high.mmcss_scheduler = true;
        high.power_plan = true;
        high.hags_flip_model = true;

        let mut low = empty_status();
        low.accessibility_hotkeys = true;
        low.edge_webview_bloat = true;
        low.win11_ai_widgets = true;

        let high_score = compute_weighted_score(&high, false);
        let low_score = compute_weighted_score(&low, false);
        assert!(
            high_score > low_score * 3,
            "3 high-impact tweaks ({high_score}) should vastly outscore 3 low-impact tweaks ({low_score})"
        );
    }
}
