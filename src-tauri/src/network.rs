use regex::Regex;
use serde::{Deserialize, Serialize};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use crate::util::{is_elevated, round1, run_cmd, run_ps};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RegionPingItem {
    pub id: String,
    pub region: String,
    pub city: String,
    pub host: String,
    pub median_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_pct: u32,
    pub reachable: bool,
    pub is_best: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RegionPingResponse {
    pub game_id: String,
    pub best_region: String,
    pub best_ms: Option<f64>,
    pub regions: Vec<RegionPingItem>,
}

fn probe_host_tcp(host: &str, port: u16) -> (Option<f64>, Option<f64>, u32) {
    let addr: Option<SocketAddr> = (host, port)
        .to_socket_addrs()
        .ok()
        .and_then(|mut it| it.find(|a| a.is_ipv4()));
    let Some(target) = addr else {
        return (None, None, 100);
    };

    // 1 warm-up + 4 measured probes
    let _ = TcpStream::connect_timeout(&target, Duration::from_millis(650));
    let mut rtts = Vec::with_capacity(4);
    let mut failed = 0u32;
    for _ in 0..4 {
        let t0 = Instant::now();
        if TcpStream::connect_timeout(&target, Duration::from_millis(650)).is_ok() {
            rtts.push(t0.elapsed().as_secs_f64() * 1000.0);
        } else {
            failed += 1;
        }
    }

    if rtts.is_empty() {
        return (None, None, 100);
    }

    rtts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = rtts[rtts.len() / 2];
    let jitter = if rtts.len() >= 2 {
        let diffs: f64 = rtts.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        diffs / (rtts.len() - 1) as f64
    } else {
        0.0
    };
    let loss_pct = (failed * 100) / 4;
    (Some(round1(median)), Some(round1(jitter)), loss_pct)
}

pub fn ping_game_regions(game_id: &str) -> RegionPingResponse {
    let catalog = [
        ("us_east", "US East", "Virginia", "dynamodb.us-east-1.amazonaws.com"),
        ("us_central", "US Central", "Ohio / Midwest", "dynamodb.us-east-2.amazonaws.com"),
        ("us_west", "US West", "Oregon", "dynamodb.us-west-2.amazonaws.com"),
        ("eu_central", "EU Central", "Frankfurt", "dynamodb.eu-central-1.amazonaws.com"),
        ("eu_west", "EU West", "London", "dynamodb.eu-west-2.amazonaws.com"),
        ("ap_east", "Asia East", "Tokyo", "dynamodb.ap-northeast-1.amazonaws.com"),
    ];

    let mut regions: Vec<RegionPingItem> = std::thread::scope(|s| {
        let handles: Vec<_> = catalog
            .into_iter()
            .map(|(id, region, city, host)| {
                s.spawn(move || {
                    let (med, jit, loss) = probe_host_tcp(host, 443);
                    RegionPingItem {
                        id: id.into(),
                        region: region.into(),
                        city: city.into(),
                        host: host.into(),
                        median_ms: med,
                        jitter_ms: jit,
                        loss_pct: loss,
                        reachable: med.is_some(),
                        is_best: false,
                    }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    let mut best_region = "Unavailable".to_string();
    let mut best_ms = None;
    if let Some((idx, ms)) = regions
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.median_ms.map(|m| (i, m)))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
    {
        regions[idx].is_best = true;
        best_region = format!("{} ({})", regions[idx].region, regions[idx].city);
        best_ms = Some(ms);
    }

    RegionPingResponse {
        game_id: game_id.to_string(),
        best_region,
        best_ms,
        regions,
    }
}

// ---------------- AUTO-MTU FINDER & APPLIER ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MtuProbeResponse {
    pub adapter_name: String,
    pub current_mtu: u32,
    pub optimal_mtu: u32,
    pub max_payload: u32,
    pub already_optimal: bool,
    pub note: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ActiveMtuInfo {
    #[serde(default)]
    adapter_name: String,
    #[serde(default)]
    current_mtu: u32,
}

fn ping_df_succeeds(payload: u32) -> bool {
    let size_str = payload.to_string();
    let res = run_cmd("ping.exe", &["-n", "1", "-f", "-l", &size_str, "-w", "450", "1.1.1.1"]);
    let out = res.stdout.to_ascii_lowercase();
    res.code == 0 && !out.contains("fragmented") && !out.contains("100% loss")
}

pub fn find_optimal_mtu() -> MtuProbeResponse {
    let ps = r#"
        $ErrorActionPreference = 'SilentlyContinue'
        $nic = Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | Sort-Object InterfaceMetric | Select-Object -First 1
        $name = 'Active Network'; $mtu = 1500
        if ($nic) {
          $name = $nic.Name
          $ipif = Get-NetIPInterface -InterfaceIndex $nic.ifIndex -AddressFamily IPv4 | Select-Object -First 1
          if ($ipif -and $ipif.NlMtu) { $mtu = [int]$ipif.NlMtu }
        }
        [PSCustomObject]@{ adapterName = $name; currentMtu = $mtu } | ConvertTo-Json -Compress
    "#;
    let info: ActiveMtuInfo = serde_json::from_str(&run_ps(ps).stdout).unwrap_or_default();
    let adapter_name = if info.adapter_name.is_empty() {
        "Active Network".into()
    } else {
        info.adapter_name
    };
    let current_mtu = if info.current_mtu == 0 { 1500 } else { info.current_mtu };

    // Fast path: check 1472 first (MTU 1500)
    let max_payload = if ping_df_succeeds(1472) {
        1472
    } else {
        let mut lo = 1252u32; // MTU 1280 minimum
        let mut hi = 1471u32;
        let mut best = 1252u32;
        while lo <= hi {
            let mid = (lo + hi) / 2;
            if ping_df_succeeds(mid) {
                best = mid;
                lo = mid + 1;
            } else {
                if mid == 0 {
                    break;
                }
                hi = mid - 1;
            }
        }
        best
    };

    let optimal_mtu = (max_payload + 28).clamp(1280, 1500);
    let already_optimal = current_mtu == optimal_mtu;
    let note = if already_optimal {
        format!(
            "Your adapter MTU ({}B) already matches the largest non-fragmenting path to your ISP.",
            current_mtu
        )
    } else {
        format!(
            "Largest non-fragmenting packet is {}B payload (+28B header = {}B MTU). Lowering from {}B prevents mid-route fragmentation.",
            max_payload, optimal_mtu, current_mtu
        )
    };

    MtuProbeResponse {
        adapter_name,
        current_mtu,
        optimal_mtu,
        max_payload,
        already_optimal,
        note,
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetActionResponse {
    pub ok: bool,
    pub detail: String,
}

pub fn apply_mtu(mtu: u32) -> Result<NetActionResponse, String> {
    if !is_elevated() {
        return Err("Administrator permission needed to change network adapter MTU.".into());
    }
    if !(1280..=1500).contains(&mtu) {
        return Err("MTU must be between 1280 and 1500 bytes.".into());
    }
    let ps = format!(
        r#"
        $nic = Get-NetAdapter | Where-Object {{ $_.Status -eq 'Up' }} | Sort-Object InterfaceMetric | Select-Object -First 1
        if (-not $nic) {{ throw "No active network adapter found." }}
        $name = $nic.Name
        netsh interface ipv4 set subinterface "$name" mtu={mtu} store=persistent | Out-Null
        Write-Output "Set $name IPv4 MTU to {mtu} bytes (persistent)."
        "#
    );
    let res = run_ps(&ps);
    if res.code != 0 {
        return Err(if res.stderr.is_empty() {
            "Failed to apply MTU setting.".into()
        } else {
            res.stderr
        });
    }
    Ok(NetActionResponse {
        ok: true,
        detail: res.stdout.lines().last().unwrap_or("MTU updated.").to_string(),
    })
}

// ---------------- HOP-BY-HOP ROUTE INSPECTOR ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RouteHop {
    pub hop: u32,
    pub ip: String,
    pub avg_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub role: String,
    pub timed_out: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RouteTraceResponse {
    pub target: String,
    pub total_hops: usize,
    pub diagnosis: String,
    pub hops: Vec<RouteHop>,
}

pub fn trace_game_route(target_host: &str) -> Result<RouteTraceResponse, String> {
    let clean = target_host.trim();
    if clean.is_empty()
        || clean.len() > 120
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err("Invalid trace target host.".into());
    }

    let res = run_cmd("tracert.exe", &["-d", "-h", "14", "-w", "450", clean]);
    let hop_re = Regex::new(r"^\s*(\d+)\s+(.+)$").unwrap();
    let ms_re = Regex::new(r"(<1|\d+)\s*ms").unwrap();
    let ip_re = Regex::new(r"(\d{1,3}(?:\.\d{1,3}){3})").unwrap();

    let mut hops = Vec::new();
    for line in res.stdout.lines() {
        let Some(cap) = hop_re.captures(line) else { continue };
        let Ok(hop_num) = cap[1].parse::<u32>() else { continue };
        let rest = &cap[2];

        let mut times = Vec::new();
        for m in ms_re.captures_iter(rest) {
            if &m[1] == "<1" {
                times.push(0.5);
            } else if let Ok(v) = m[1].parse::<f64>() {
                times.push(v);
            }
        }
        let ip = ip_re
            .captures(rest)
            .map(|c| c[1].to_string())
            .unwrap_or_else(|| "*".into());
        let timed_out = ip == "*" && times.is_empty();
        let avg_ms = if !times.is_empty() {
            Some(round1(times.iter().sum::<f64>() / times.len() as f64))
        } else {
            None
        };
        let max_ms = times
            .iter()
            .copied()
            .fold(None, |acc: Option<f64>, v| Some(acc.map_or(v, |a| a.max(v))));

        let role = if timed_out {
            "ICMP filtered".into()
        } else if hop_num == 1 {
            "Local router".into()
        } else if hop_num <= 3 {
            "ISP access".into()
        } else {
            "Transit / Backbone".into()
        };

        hops.push(RouteHop {
            hop: hop_num,
            ip,
            avg_ms,
            max_ms: max_ms.map(round1),
            role,
            timed_out,
        });
    }

    if let Some(last) = hops.last_mut() {
        if !last.timed_out {
            last.role = "Destination".into();
        }
    }

    let diagnosis = if let Some(first) = hops.first() {
        if let Some(ms) = first.avg_ms {
            if ms >= 8.0 {
                format!(
                    "Hop 1 (your router) averaged {} ms — local Wi-Fi interference or router bufferbloat is adding latency before packets even reach your ISP.",
                    ms
                )
            } else if let Some(last_ms) = hops.iter().rev().find_map(|h| h.avg_ms) {
                format!(
                    "Local router hop is clean ({} ms). Reached {} in {} hops ({} ms total).",
                    ms, clean, hops.len(), last_ms
                )
            } else {
                format!("Local router hop is clean ({} ms). Completed {} hops.", ms, hops.len())
            }
        } else {
            format!("Completed {} hops to {}.", hops.len(), clean)
        }
    } else {
        "No route hops returned (ICMP may be blocked on this network).".into()
    };

    Ok(RouteTraceResponse {
        target: clean.to_string(),
        total_hops: hops.len(),
        diagnosis,
        hops,
    })
}

// ---------------- CLOUDFLARE WARP (FREE BACKBONE RELAY) ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WarpStatusResponse {
    pub installed: bool,
    pub connected: bool,
    pub status_text: String,
    pub edge_ms: Option<f64>,
    pub download_url: String,
}

fn find_warp_cli() -> Option<PathBuf> {
    let default_path = PathBuf::from(r"C:\Program Files\Cloudflare\Cloudflare WARP\warp-cli.exe");
    if default_path.exists() {
        return Some(default_path);
    }
    let check = run_cmd("where.exe", &["warp-cli.exe"]);
    if check.code == 0 {
        if let Some(first) = check.stdout.lines().next() {
            let p = PathBuf::from(first.trim());
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

pub fn get_warp_status() -> WarpStatusResponse {
    let (edge_ms, _, _) = probe_host_tcp("1.1.1.1", 443);
    if let Some(cli) = find_warp_cli() {
        let res = run_cmd(&cli.to_string_lossy(), &["status"]);
        let low = res.stdout.to_ascii_lowercase();
        let connected = low.contains("status update: connected") || low.contains("status: connected");
        let status_text = if connected {
            "Connected (Cloudflare Backbone Active)".into()
        } else {
            "Installed (Disconnected — Direct ISP)".into()
        };
        WarpStatusResponse {
            installed: true,
            connected,
            status_text,
            edge_ms,
            download_url: "https://1.1.1.1/".into(),
        }
    } else {
        WarpStatusResponse {
            installed: false,
            connected: false,
            status_text: "Not installed (Optional free WireGuard backbone)".into(),
            edge_ms,
            download_url: "https://1.1.1.1/".into(),
        }
    }
}

pub fn toggle_warp(connect: bool) -> Result<NetActionResponse, String> {
    let Some(cli) = find_warp_cli() else {
        return Err("Cloudflare WARP is not installed. Download it free from https://1.1.1.1/".into());
    };
    let arg = if connect { "connect" } else { "disconnect" };
    let res = run_cmd(&cli.to_string_lossy(), &[arg]);
    if res.code != 0 {
        return Err(if res.stderr.is_empty() {
            format!("warp-cli {} failed.", arg)
        } else {
            res.stderr
        });
    }
    Ok(NetActionResponse {
        ok: true,
        detail: if connect {
            "Connected to Cloudflare WARP free backbone relay.".into()
        } else {
            "Disconnected Cloudflare WARP (back to Direct ISP routing).".into()
        },
    })
}
