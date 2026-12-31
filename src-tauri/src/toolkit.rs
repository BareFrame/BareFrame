use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use sysinfo::System;
use crate::util::{is_elevated, local_appdata, round1, round2, run_ps};

// ---------------- NATIVE RUST STANDBY RAM & SHADER CACHE CLEANER ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CleanStatusResponse {
    #[serde(rename = "totalRamGB")]
    pub total_ram_gb: f64,
    #[serde(rename = "freeRamGB")]
    pub free_ram_gb: f64,
    #[serde(rename = "cachedStandbyMB")]
    pub cached_standby_mb: f64,
    #[serde(rename = "shaderTempMB")]
    pub shader_temp_mb: f64,
    pub shader_temp_files: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CleanRunResponse {
    pub ok: bool,
    pub purged_standby: bool,
    #[serde(rename = "standbyFreedMB")]
    pub standby_freed_mb: f64,
    #[serde(rename = "cacheFreedMB")]
    pub cache_freed_mb: f64,
    pub files_removed: usize,
    #[serde(rename = "freeRamBeforeGB")]
    pub free_ram_before_gb: f64,
    #[serde(rename = "freeRamAfterGB")]
    pub free_ram_after_gb: f64,
}

fn cache_target_dirs() -> Vec<PathBuf> {
    let local = local_appdata();
    let local_low = local
        .parent()
        .map(|p| p.join("LocalLow"))
        .unwrap_or_else(|| local.clone());
    let mut dirs = vec![
        env::temp_dir(),
        local.join("D3DSCache"),
        local.join("NVIDIA").join("DXCache"),
        local.join("NVIDIA").join("GLCache"),
        local_low.join("NVIDIA").join("PerDriverVersion").join("DXCache"),
        local.join("AMD").join("DxCache"),
        local.join("AMD").join("DxcCache"),
        local.join("AMD").join("VkCache"),
        local.join("AMD").join("GLCache"),
        local_low.join("Intel").join("ShaderCache"),
        local.join("VALORANT").join("Saved").join("Shaders"),
        local.join("FortniteGame").join("Saved").join("Shaders"),
        local.join("CrashDumps"),
    ];
    let win_temp = PathBuf::from(r"C:\Windows\Temp");
    if is_elevated() && win_temp.exists() {
        dirs.push(win_temp);
    }
    dirs.dedup();
    dirs
}

fn measure_dir_files(dir: &Path, depth: usize) -> (u64, usize) {
    if depth > 4 || !dir.exists() {
        return (0, 0);
    }
    let mut bytes = 0u64;
    let mut count = 0usize;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    // Skip BareFrame's own active temp scripts if any
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.starts_with("bf-") || fname.starts_with("bareframe-") {
                        continue;
                    }
                    bytes += meta.len();
                    count += 1;
                } else if meta.is_dir() {
                    let (b, c) = measure_dir_files(&p, depth + 1);
                    bytes += b;
                    count += c;
                }
            }
        }
    }
    (bytes, count)
}

fn delete_unlocked_files(dir: &Path, depth: usize) -> (u64, usize) {
    if depth > 4 || !dir.exists() {
        return (0, 0);
    }
    let mut freed = 0u64;
    let mut removed = 0usize;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with("bf-") || fname.starts_with("bareframe-") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    let len = meta.len();
                    if fs::remove_file(&p).is_ok() {
                        freed += len;
                        removed += 1;
                    }
                } else if meta.is_dir() {
                    let (b, c) = delete_unlocked_files(&p, depth + 1);
                    freed += b;
                    removed += c;
                    let _ = fs::remove_dir(&p); // only removes if empty & unlocked
                }
            }
        }
    }
    (freed, removed)
}

/// Enables a named Win32 privilege (e.g. `SeProfileSingleProcessPrivilege`) on the current process token.
fn enable_current_privilege(priv_name: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LUID};
    use windows_sys::Win32::Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        ) == 0
        {
            return false;
        }

        let mut wide: Vec<u16> = priv_name.encode_utf16().collect();
        wide.push(0);
        let mut luid = LUID { LowPart: 0, HighPart: 0 };
        if LookupPrivilegeValueW(std::ptr::null(), wide.as_ptr(), &mut luid) == 0 {
            CloseHandle(token);
            return false;
        }

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let ok = AdjustTokenPrivileges(
            token,
            0,
            &tp,
            std::mem::size_of::<TOKEN_PRIVILEGES>() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        CloseHandle(token);
        ok != 0
    }
}

/// Calls `ntdll!NtSetSystemInformation(SystemMemoryListInformation = 80)` directly in pure Rust (~15 ms).
fn purge_standby_list_native() -> Result<(), String> {
    use libloading::{Library, Symbol};
    if !is_elevated() {
        return Err("Administrator permission needed to purge Windows Standby RAM.".into());
    }

    let _ = enable_current_privilege("SeIncreaseQuotaPrivilege");
    if !enable_current_privilege("SeProfileSingleProcessPrivilege") {
        return Err("Could not acquire SeProfileSingleProcessPrivilege.".into());
    }

    type NtSetSystemInformationFn = unsafe extern "system" fn(i32, *const i32, u32) -> i32;

    unsafe {
        let ntdll = Library::new("ntdll.dll").map_err(|e| e.to_string())?;
        let nt_set: Symbol<NtSetSystemInformationFn> = ntdll
            .get(b"NtSetSystemInformation\0")
            .map_err(|e| e.to_string())?;

        // 80 = SystemMemoryListInformation
        // Command 2 = MemoryEmptyWorkingSets, Command 3 = MemoryFlushModifiedList, Command 4 = MemoryPurgeStandbyList
        let cmd_flush: i32 = 3;
        let _ = nt_set(80, &cmd_flush, std::mem::size_of::<i32>() as u32);

        let cmd_standby: i32 = 4;
        let status = nt_set(80, &cmd_standby, std::mem::size_of::<i32>() as u32);
        if status < 0 {
            return Err(format!("NtSetSystemInformation returned 0x{:08X}", status as u32));
        }
    }
    Ok(())
}

pub fn get_cleaner_status() -> CleanStatusResponse {
    let mut sys = System::new();
    sys.refresh_memory();
    let total_ram_gb = round2(sys.total_memory() as f64 / 1_073_741_824.0);
    let free_ram_gb = round2(sys.available_memory() as f64 / 1_073_741_824.0);
    // Estimate reclaimable standby cache from difference between available and strictly free pages via WMI/perf or conservative ratio
    let used_bytes = sys.used_memory();
    let avail_bytes = sys.available_memory();
    let cached_est_mb = round1((avail_bytes.min(used_bytes / 2) as f64 / 1_048_576.0) * 0.45);

    let mut total_bytes = 0u64;
    let mut total_files = 0usize;
    for d in cache_target_dirs() {
        let (b, c) = measure_dir_files(&d, 0);
        total_bytes += b;
        total_files += c;
    }

    CleanStatusResponse {
        total_ram_gb,
        free_ram_gb,
        cached_standby_mb: cached_est_mb,
        shader_temp_mb: round1(total_bytes as f64 / 1_048_576.0),
        shader_temp_files: total_files,
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CleanRunInput {
    pub purge_standby: Option<bool>,
    pub clean_caches: Option<bool>,
}

pub fn run_cleaner(opts: CleanRunInput) -> Result<CleanRunResponse, String> {
    let do_standby = opts.purge_standby.unwrap_or(true);
    let do_caches = opts.clean_caches.unwrap_or(true);

    let mut sys = System::new();
    sys.refresh_memory();
    let before_avail = sys.available_memory();
    let free_before_gb = round2(before_avail as f64 / 1_073_741_824.0);

    let mut purged_standby = false;
    if do_standby {
        purge_standby_list_native()?;
        purged_standby = true;
    }

    let mut freed_bytes = 0u64;
    let mut files_removed = 0usize;
    if do_caches {
        for d in cache_target_dirs() {
            let (b, c) = delete_unlocked_files(&d, 0);
            freed_bytes += b;
            files_removed += c;
        }
    }

    std::thread::sleep(Duration::from_millis(80));
    sys.refresh_memory();
    let after_avail = sys.available_memory();
    let free_after_gb = round2(after_avail as f64 / 1_073_741_824.0);
    let standby_diff_mb = if after_avail > before_avail {
        round1((after_avail - before_avail) as f64 / 1_048_576.0)
    } else {
        0.0
    };

    Ok(CleanRunResponse {
        ok: true,
        purged_standby,
        standby_freed_mb: standby_diff_mb,
        cache_freed_mb: round1(freed_bytes as f64 / 1_048_576.0),
        files_removed,
        free_ram_before_gb: free_before_gb,
        free_ram_after_gb: free_after_gb,
    })
}

// ---------------- NATIVE RUST GAMING DNS BENCHMARK & SWITCHER ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DnsProviderResult {
    pub id: String,
    pub name: String,
    pub primary: String,
    pub secondary: String,
    pub median_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub reachable: bool,
    pub is_fastest: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DnsBenchmarkResponse {
    pub adapter_name: String,
    pub current_dns: Vec<String>,
    pub active_provider_id: String,
    pub providers: Vec<DnsProviderResult>,
}

/// Builds a minimal 29-byte RFC 1035 UDP DNS A-record query for `one.one.one.one`.
fn build_dns_query_packet(tx_id: u16) -> [u8; 33] {
    let mut pkt = [0u8; 33];
    pkt[0..2].copy_from_slice(&tx_id.to_be_bytes());
    pkt[2] = 0x01; // Recursion Desired
    pkt[5] = 0x01; // QDCOUNT = 1
    // QNAME: 3 "one" 3 "one" 3 "one" 3 "one" 0 (17 bytes: idx 12..29)
    let qname: [u8; 17] = [
        3, b'o', b'n', b'e',
        3, b'o', b'n', b'e',
        3, b'o', b'n', b'e',
        3, b'o', b'n', b'e',
        0,
    ];
    pkt[12..29].copy_from_slice(&qname);
    pkt[29..31].copy_from_slice(&1u16.to_be_bytes()); // QTYPE = A
    pkt[31..33].copy_from_slice(&1u16.to_be_bytes()); // QCLASS = IN
    pkt
}

fn probe_dns_ip(ip: Ipv4Addr) -> Option<(f64, f64)> {
    let target = SocketAddr::new(IpAddr::V4(ip), 53);
    let mut rtts = Vec::with_capacity(4);

    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        let _ = sock.set_read_timeout(Some(Duration::from_millis(550)));
        let _ = sock.set_write_timeout(Some(Duration::from_millis(550)));
        if sock.connect(target).is_ok() {
            let mut resp = [0u8; 256];
            // 1 warm-up + 4 measured UDP DNS queries
            for i in 0..5u16 {
                let pkt = build_dns_query_packet(0x4200 + i);
                let t0 = Instant::now();
                if sock.send(&pkt).is_ok() {
                    if let Ok(n) = sock.recv(&mut resp) {
                        if n >= 12 && resp[0] == pkt[0] && resp[1] == pkt[1] && i > 0 {
                            rtts.push(t0.elapsed().as_secs_f64() * 1000.0);
                        }
                    }
                }
            }
        }
    }

    // Fallback to TCP port 53 handshake if network intercepts/blocks UDP 53
    if rtts.is_empty() {
        for _ in 0..3 {
            let t0 = Instant::now();
            if TcpStream::connect_timeout(&target, Duration::from_millis(550)).is_ok() {
                rtts.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
        }
    }

    if rtts.is_empty() {
        return None;
    }

    rtts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = rtts[rtts.len() / 2];
    let jitter = if rtts.len() >= 2 {
        let diffs: f64 = rtts.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        diffs / (rtts.len() - 1) as f64
    } else {
        0.0
    };
    Some((round1(median), round1(jitter)))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ActiveDnsProbe {
    #[serde(default)]
    adapter_name: String,
    #[serde(default)]
    servers: Vec<String>,
}

const ACTIVE_NIC_PS: &str = r#"
$route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -AddressFamily IPv4 -ErrorAction SilentlyContinue | Sort-Object RouteMetric, InterfaceMetric | Select-Object -First 1
$nic = if ($route) { Get-NetAdapter -InterfaceIndex $route.InterfaceIndex -ErrorAction SilentlyContinue } else { $null }
if (-not $nic) { $nic = Get-NetAdapter -Physical -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Up' } | Select-Object -First 1 }
if (-not $nic) { $nic = Get-NetAdapter -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Up' } | Select-Object -First 1 }
"#;

pub fn benchmark_dns() -> DnsBenchmarkResponse {
    let catalog = [
        ("cloudflare", "Cloudflare", Ipv4Addr::new(1, 1, 1, 1), "1.1.1.1", "1.0.0.1"),
        ("google", "Google", Ipv4Addr::new(8, 8, 8, 8), "8.8.8.8", "8.8.4.4"),
        ("quad9", "Quad9", Ipv4Addr::new(9, 9, 9, 9), "9.9.9.9", "149.112.112.112"),
        ("opendns", "OpenDNS", Ipv4Addr::new(208, 67, 222, 222), "208.67.222.222", "208.67.220.220"),
    ];

    let (active_info, mut results) = std::thread::scope(|s| {
        let h_act = s.spawn(|| {
            let ps = format!(
                r#"
                $ErrorActionPreference = 'SilentlyContinue'
                {ACTIVE_NIC_PS}
                $svrs = @()
                $name = 'None'
                if ($nic) {{
                  $name = $nic.Name
                  $dns = Get-DnsClientServerAddress -InterfaceIndex $nic.ifIndex -AddressFamily IPv4
                  if ($dns -and $dns.ServerAddresses) {{ $svrs = @($dns.ServerAddresses) }}
                }}
                [PSCustomObject]@{{ adapterName = $name; servers = $svrs }} | ConvertTo-Json -Compress
            "#
            );
            let out = run_ps(&ps);
            serde_json::from_str::<ActiveDnsProbe>(&out.stdout).unwrap_or_default()
        });

        let handles: Vec<_> = catalog
            .into_iter()
            .map(|(id, name, ip, p1, p2)| {
                s.spawn(move || {
                    let res = probe_dns_ip(ip);
                    DnsProviderResult {
                        id: id.into(),
                        name: name.into(),
                        primary: p1.into(),
                        secondary: p2.into(),
                        median_ms: res.map(|x| x.0),
                        jitter_ms: res.map(|x| x.1),
                        reachable: res.is_some(),
                        is_fastest: false,
                    }
                })
            })
            .collect();

        let vec_res: Vec<DnsProviderResult> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        (h_act.join().unwrap(), vec_res)
    });

    // Mark lowest median_ms as fastest
    if let Some(best_idx) = results
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.median_ms.map(|ms| (i, ms)))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
    {
        results[best_idx].is_fastest = true;
    }

    let first_cur = active_info.servers.first().map(|s| s.as_str()).unwrap_or("");
    let active_provider_id = match first_cur {
        "1.1.1.1" | "1.0.0.1" => "cloudflare",
        "8.8.8.8" | "8.8.4.4" => "google",
        "9.9.9.9" | "149.112.112.112" => "quad9",
        "208.67.222.222" | "208.67.220.220" => "opendns",
        _ => "dhcp",
    }
    .to_string();

    DnsBenchmarkResponse {
        adapter_name: if active_info.adapter_name.is_empty() {
            "Active Network".into()
        } else {
            active_info.adapter_name
        },
        current_dns: active_info.servers,
        active_provider_id,
        providers: results,
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApplyDnsResponse {
    pub ok: bool,
    pub adapter_name: String,
    pub provider_id: String,
    pub detail: String,
}

pub fn apply_dns_provider(provider_id: &str) -> Result<ApplyDnsResponse, String> {
    if !is_elevated() {
        return Err("Administrator permission needed to update network DNS settings.".into());
    }

    let pair = match provider_id {
        "cloudflare" => Some(("1.1.1.1", "1.0.0.1", "Cloudflare (1.1.1.1)")),
        "google" => Some(("8.8.8.8", "8.8.4.4", "Google (8.8.8.8)")),
        "quad9" => Some(("9.9.9.9", "149.112.112.112", "Quad9 (9.9.9.9)")),
        "opendns" => Some(("208.67.222.222", "208.67.220.220", "OpenDNS (208.67.222.222)")),
        "dhcp" => None,
        _ => return Err(format!("Unknown DNS provider: {}", provider_id)),
    };

    let script = if let Some((p1, p2, label)) = pair {
        format!(
            r#"
            {ACTIVE_NIC_PS}
            if (-not $nic) {{ throw "No active network adapter found." }}
            Set-DnsClientServerAddress -InterfaceIndex $nic.ifIndex -ServerAddresses @('{p1}','{p2}') -ErrorAction Stop
            Clear-DnsClientCache -ErrorAction SilentlyContinue
            Write-Output "$($nic.Name)|Applied {label} and flushed DNS cache."
            "#
        )
    } else {
        format!(
            r#"
            {ACTIVE_NIC_PS}
            if (-not $nic) {{ throw "No active network adapter found." }}
            Set-DnsClientServerAddress -InterfaceIndex $nic.ifIndex -ResetServerAddresses -ErrorAction Stop
            Clear-DnsClientCache -ErrorAction SilentlyContinue
            Write-Output "$($nic.Name)|Restored automatic ISP (DHCP) DNS and flushed DNS cache."
            "#
        )
    };

    let res = run_ps(&script);
    if res.code != 0 {
        return Err(if res.stderr.is_empty() {
            "Failed to configure DNS server addresses.".into()
        } else {
            res.stderr
        });
    }

    let line = res.stdout.lines().last().unwrap_or("Adapter|DNS updated.");
    let mut parts = line.splitn(2, '|');
    let adapter_name = parts.next().unwrap_or("Network").trim().to_string();
    let detail = parts.next().unwrap_or("DNS updated.").trim().to_string();

    Ok(ApplyDnsResponse {
        ok: true,
        adapter_name,
        provider_id: provider_id.to_string(),
        detail,
    })
}

// ---------------- NATIVE RUST NETWORK ROUTING & PC STACK DIAGNOSTICS ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RouteProbeResult {
    pub id: String,
    pub label: String,
    pub target: String,
    pub median_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub reachable: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetStackSummary {
    pub adapter_name: String,
    pub link_type: String,
    pub gateway: String,
    pub interface_metric: u32,
    pub mtu: u32,
    pub pmtu_discovery: bool,
    pub afd_fast_udp: bool,
    pub llmnr_disabled: bool,
    pub tcp_rss_enabled: bool,
    pub tcp_ecn_disabled: bool,
    pub tcp_timestamps_disabled: bool,
    pub routing_optimized: bool,
    pub stack_optimized: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetRouteInspectResponse {
    pub stack: NetStackSummary,
    pub routes: Vec<RouteProbeResult>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetRouteActionResponse {
    pub ok: bool,
    pub detail: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct NetAdapterProbe {
    #[serde(default)]
    adapter_name: String,
    #[serde(default)]
    link_type: String,
    #[serde(default)]
    gateway: String,
    #[serde(default)]
    interface_metric: u32,
    #[serde(default)]
    mtu: u32,
    #[serde(default)]
    rss_enabled: bool,
    #[serde(default)]
    ecn_disabled: bool,
    #[serde(default)]
    timestamps_disabled: bool,
}

fn probe_tcp_route(ip: Ipv4Addr, port: u16) -> Option<(f64, f64)> {
    let target = SocketAddr::new(IpAddr::V4(ip), port);
    let mut rtts = Vec::with_capacity(4);
    for i in 0..5 {
        let t0 = Instant::now();
        if TcpStream::connect_timeout(&target, Duration::from_millis(600)).is_ok() && i > 0 {
            rtts.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    if rtts.is_empty() {
        return None;
    }
    rtts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = rtts[rtts.len() / 2];
    let jitter = if rtts.len() >= 2 {
        let diffs: f64 = rtts.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        diffs / (rtts.len() - 1) as f64
    } else {
        0.0
    };
    Some((round1(median), round1(jitter)))
}

pub fn inspect_network_routing() -> NetRouteInspectResponse {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let pmtu_discovery = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters")
        .and_then(|k| k.get_value::<u32, _>("EnablePMTUDiscovery"))
        .unwrap_or(0)
        == 1;
    let neg_ttl_zero = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters")
        .and_then(|k| k.get_value::<u32, _>("MaxNegativeCacheTtl"))
        .ok()
        == Some(0);
    let afd_fast_udp = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Services\AFD\Parameters")
        .and_then(|k| k.get_value::<u32, _>("FastSendDatagramThreshold"))
        .unwrap_or(0)
        >= 1500;
    let llmnr_disabled = hklm
        .open_subkey(r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient")
        .and_then(|k| k.get_value::<u32, _>("EnableMulticast"))
        .ok()
        == Some(0);

    let (adapter_info, routes) = std::thread::scope(|s| {
        let h_net = s.spawn(|| {
            let ps = r#"
                $ErrorActionPreference = 'SilentlyContinue'
                $nic = Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | Sort-Object InterfaceMetric | Select-Object -First 1
                $name = 'None'; $ltype = 'Offline'; $gw = '—'; $metric = 0; $mtu = 1500
                if ($nic) {
                  $name = $nic.Name
                  $ltype = if ($nic.PhysicalMediaType -match '802\.11|Wireless') { 'Wi-Fi' } else { 'Ethernet' }
                  $ipif = Get-NetIPInterface -InterfaceIndex $nic.ifIndex -AddressFamily IPv4 | Select-Object -First 1
                  if ($ipif) {
                    $metric = [int]$ipif.InterfaceMetric
                    if ($ipif.NlMtu) { $mtu = [int]$ipif.NlMtu }
                  }
                  $rt = Get-NetRoute -InterfaceIndex $nic.ifIndex -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric | Select-Object -First 1
                  if ($rt -and $rt.NextHop) { $gw = $rt.NextHop }
                }
                $tcp = (netsh int tcp show global 2>$null) -join "`n"
                $rss = [bool]($tcp -match 'Receive-Side Scaling State\s*:\s*enabled')
                $ecn = [bool]($tcp -match 'ECN Capability\s*:\s*disabled')
                $ts  = [bool]($tcp -match 'Timestamps\s*:\s*disabled')
                [PSCustomObject]@{
                  adapterName = $name
                  linkType = $ltype
                  gateway = $gw
                  interfaceMetric = $metric
                  mtu = $mtu
                  rssEnabled = $rss
                  ecnDisabled = $ecn
                  timestampsDisabled = $ts
                } | ConvertTo-Json -Compress
            "#;
            let out = run_ps(ps);
            serde_json::from_str::<NetAdapterProbe>(&out.stdout).unwrap_or_default()
        });

        let endpoints = [
            ("cf_edge", "Cloudflare Edge", Ipv4Addr::new(1, 1, 1, 1), 443u16),
            ("google_bb", "Google Backbone", Ipv4Addr::new(8, 8, 8, 8), 443u16),
            ("quad9_any", "Quad9 Anycast", Ipv4Addr::new(9, 9, 9, 9), 443u16),
            ("cf_alt", "Cloudflare Alt Route", Ipv4Addr::new(1, 0, 0, 1), 443u16),
        ];

        let handles: Vec<_> = endpoints
            .into_iter()
            .map(|(id, label, ip, port)| {
                s.spawn(move || {
                    let res = probe_tcp_route(ip, port);
                    RouteProbeResult {
                        id: id.into(),
                        label: label.into(),
                        target: ip.to_string(),
                        median_ms: res.map(|x| x.0),
                        jitter_ms: res.map(|x| x.1),
                        reachable: res.is_some(),
                    }
                })
            })
            .collect();

        let vec_routes: Vec<RouteProbeResult> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        (h_net.join().unwrap(), vec_routes)
    });

    let stack = NetStackSummary {
        adapter_name: if adapter_info.adapter_name.is_empty() {
            "Active Network".into()
        } else {
            adapter_info.adapter_name
        },
        link_type: if adapter_info.link_type.is_empty() {
            "Unknown".into()
        } else {
            adapter_info.link_type
        },
        gateway: if adapter_info.gateway.is_empty() {
            "—".into()
        } else {
            adapter_info.gateway
        },
        interface_metric: adapter_info.interface_metric,
        mtu: if adapter_info.mtu == 0 { 1500 } else { adapter_info.mtu },
        pmtu_discovery,
        afd_fast_udp,
        llmnr_disabled,
        tcp_rss_enabled: adapter_info.rss_enabled,
        tcp_ecn_disabled: adapter_info.ecn_disabled,
        tcp_timestamps_disabled: adapter_info.timestamps_disabled,
        routing_optimized: pmtu_discovery && neg_ttl_zero,
        stack_optimized: afd_fast_udp && llmnr_disabled && adapter_info.rss_enabled,
    };

    NetRouteInspectResponse { stack, routes }
}

pub fn flush_network_routes() -> Result<NetRouteActionResponse, String> {
    if !is_elevated() {
        return Err("Administrator permission needed to flush ARP and DNS route caches.".into());
    }
    let ps = r#"
        ipconfig /flushdns 2>$null | Out-Null
        netsh interface ip delete arpcache 2>$null | Out-Null
        netsh interface ip delete destinationcache 2>$null | Out-Null
        Write-Output 'Flushed DNS resolver cache, ARP neighbor table, and IP destination route cache.'
    "#;
    let res = run_ps(ps);
    if res.code != 0 {
        return Err(if res.stderr.is_empty() {
            "Failed to flush network route caches.".into()
        } else {
            res.stderr
        });
    }
    Ok(NetRouteActionResponse {
        ok: true,
        detail: res.stdout.lines().last().unwrap_or("Route caches flushed.").to_string(),
    })
}

pub fn optimize_network_routing_and_stack() -> Result<NetRouteActionResponse, String> {
    if !is_elevated() {
        return Err("Administrator permission needed to optimize network routing and PC TCP/UDP stack.".into());
    }
    let ps = r#"
        function Ensure-Key([string]$p) { if (-not (Test-Path $p)) { New-Item -Path $p -Force | Out-Null } }
        $tcp = 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters'
        Ensure-Key $tcp
        Set-ItemProperty -Path $tcp -Name 'EnablePMTUDiscovery' -Type DWord -Value 1 -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $tcp -Name 'EnablePMTUBHDetect' -Type DWord -Value 0 -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $tcp -Name 'DefaultTTL' -Type DWord -Value 64 -ErrorAction SilentlyContinue
        $dns = 'HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters'
        Ensure-Key $dns
        Set-ItemProperty -Path $dns -Name 'MaxNegativeCacheTtl' -Type DWord -Value 0 -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $dns -Name 'NegativeCacheTime' -Type DWord -Value 0 -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $dns -Name 'MaxCacheTtl' -Type DWord -Value 86400 -ErrorAction SilentlyContinue
        netsh interface teredo set state disabled 2>$null | Out-Null
        netsh interface isatap set state disabled 2>$null | Out-Null
        netsh interface 6to4 set state disabled 2>$null | Out-Null
        $wired = Get-NetAdapter | Where-Object { $_.Status -eq 'Up' -and $_.PhysicalMediaType -notmatch '802\.11|Wireless' } | Select-Object -First 1
        if ($wired) {
          Set-NetIPInterface -InterfaceIndex $wired.ifIndex -AddressFamily IPv4 -AutomaticMetric Disabled -InterfaceMetric 5 -ErrorAction SilentlyContinue
        }
        netsh int tcp set global rss=enabled 2>$null | Out-Null
        netsh int tcp set global ecncapability=disabled 2>$null | Out-Null
        netsh int tcp set global timestamps=disabled 2>$null | Out-Null
        netsh int tcp set global autotuninglevel=normal 2>$null | Out-Null
        netsh int tcp set global initialRto=2000 2>$null | Out-Null
        netsh int tcp set global nonsackrttresiliency=disabled 2>$null | Out-Null
        $afd = 'HKLM:\SYSTEM\CurrentControlSet\Services\AFD\Parameters'
        Ensure-Key $afd
        Set-ItemProperty -Path $afd -Name 'FastSendDatagramThreshold' -Type DWord -Value 1500 -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $afd -Name 'FastCopyReceiveThreshold' -Type DWord -Value 1500 -ErrorAction SilentlyContinue
        $llmnr = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient'
        Ensure-Key $llmnr
        Set-ItemProperty -Path $llmnr -Name 'EnableMulticast' -Type DWord -Value 0 -ErrorAction SilentlyContinue
        ipconfig /flushdns 2>$null | Out-Null
        netsh interface ip delete arpcache 2>$null | Out-Null
        netsh interface ip delete destinationcache 2>$null | Out-Null
        Write-Output 'Optimized route metric priority, Path MTU, TCP stack (RSS/ECN/Timestamps), 1500B UDP fast-path, and flushed route caches.'
    "#;
    let res = run_ps(ps);
    if res.code != 0 {
        return Err(if res.stderr.is_empty() {
            "Failed to apply network routing & stack optimizations.".into()
        } else {
            res.stderr
        });
    }
    Ok(NetRouteActionResponse {
        ok: true,
        detail: res.stdout.lines().last().unwrap_or("Network routing & PC stack optimized.").to_string(),
    })
}
