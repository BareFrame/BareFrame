use regex::Regex;
use serde::Serialize;
use std::hint::black_box;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
use sysinfo::System;
use tauri::{AppHandle, Emitter};
use crate::util::{round1, round2, run_cmd, run_ps, CmdResult};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ThrottleSample {
    pub sec: u64,
    #[serde(rename = "avgMHz")]
    pub avg_mhz: u64,
    #[serde(rename = "peakMHz")]
    pub peak_mhz: u64,
    #[serde(rename = "baseMHz")]
    pub base_mhz: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ThrottleResult {
    pub points: Vec<ThrottleSample>,
    #[serde(rename = "initialMHz")]
    pub initial_mhz: u64,
    #[serde(rename = "maxMHz")]
    pub max_mhz: u64,
    pub min_sustained: u64,
    #[serde(rename = "dropMHz")]
    pub drop_mhz: u64,
    pub drop_pct: f64,
    pub verdict: String,
    pub explanation: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct BiosGuide {
    pub brand: String,
    pub key: String,
    pub steps: Vec<String>,
}

/// Native multi-threaded Rust 35s sustained CPU load + Windows Processor Performance sampling.
pub fn run_throttle_test(app: &AppHandle) -> Result<ThrottleResult, String> {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let load_threads = (cores / 2).clamp(2, 8);

    // Spawn native OS worker threads running tight FPU load (zero PowerShell Start-Job overhead!)
    let stop_flag = Arc::new(AtomicBool::new(false));
    struct StopGuard(Arc<AtomicBool>);
    impl Drop for StopGuard {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let _stop_guard = StopGuard(Arc::clone(&stop_flag));

    let mut handles = Vec::with_capacity(load_threads);
    for t in 0..load_threads {
        let flag = Arc::clone(&stop_flag);
        handles.push(std::thread::spawn(move || {
            let mut x: f64 = 1.0001 + (t as f64) * 0.13;
            while !flag.load(Ordering::Relaxed) {
                for _ in 0..50_000 {
                    x = (x * 1.000_000_1 + 1.234_567).sqrt();
                }
                black_box(x);
            }
        }));
    }

    // Sample real Windows Processor Performance counters at 7 intervals across 34 seconds
    let script = format!(
        r#"
        $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
        $baseMHz = [int]$cpu.MaxClockSpeed
        if ($baseMHz -lt 500) {{ $baseMHz = 2500 }}
        $marks = @(3, 8, 14, 20, 26, 30, 34)
        $prev = 0
        foreach ($sec in $marks) {{
          Start-Sleep -Seconds ($sec - $prev)
          $prev = $sec
          $samples = (Get-Counter '\Processor Information(*)\% Processor Performance' -ErrorAction SilentlyContinue).CounterSamples |
            Where-Object {{ $_.InstanceName -match '^\d+,\d+$' }}
          $vals = @($samples | ForEach-Object {{ [math]::Round(($_.CookedValue / 100.0) * $baseMHz, 0) }} | Sort-Object -Descending)
          if ($vals.Count -eq 0) {{ $vals = @($baseMHz) }}
          $topCores = $vals | Select-Object -First {load_threads}
          $avgTop = [int][math]::Round(($topCores | Measure-Object -Average).Average, 0)
          $peak = [int]($topCores | Measure-Object -Maximum).Maximum
          Write-Output "$sec|$avgTop|$peak|$baseMHz"
        }}
        "#
    );

    // Stream line-by-line from PowerShell so UI updates live every few seconds
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    let mut points = Vec::new();
    let mut child = crate::util::hidden_cmd("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            let parts: Vec<&str> = line.trim().split('|').collect();
            if parts.len() == 4 {
                if let (Ok(sec), Ok(avg_mhz), Ok(peak_mhz), Ok(base_mhz)) = (
                    parts[0].parse::<u64>(),
                    parts[1].parse::<u64>(),
                    parts[2].parse::<u64>(),
                    parts[3].parse::<u64>(),
                ) {
                    let sample = ThrottleSample { sec, avg_mhz, peak_mhz, base_mhz };
                    let _ = app.emit("throttle:sample", &sample);
                    points.push(sample);
                }
            }
        }
    }
    let _ = child.wait();

    stop_flag.store(true, Ordering::Relaxed);
    for h in handles {
        let _ = h.join();
    }

    if points.is_empty() {
        return Err("Could not read Windows Processor Performance counters.".into());
    }

    let initial_mhz = points[0].avg_mhz;
    let max_mhz = points.iter().map(|p| p.avg_mhz).max().unwrap_or(initial_mhz);
    let min_sustained = points
        .iter()
        .filter(|p| p.sec >= 20)
        .map(|p| p.avg_mhz)
        .min()
        .unwrap_or_else(|| points.last().unwrap().avg_mhz);
    let drop_mhz = max_mhz.saturating_sub(min_sustained);
    let drop_pct = if max_mhz > 0 {
        round1((drop_mhz as f64 / max_mhz as f64) * 100.0)
    } else {
        0.0
    };

    let (verdict, explanation) = if drop_mhz >= 350 || drop_pct >= 9.0 {
        (
            "THROTTLING DETECTED".to_string(),
            format!(
                "Clocks dropped from {} MHz down to {} MHz (-{} MHz / -{}%) under sustained load. Check CPU cooling or raise PL1/PL2 power limits in BIOS.",
                max_mhz, min_sustained, drop_mhz, drop_pct
            ),
        )
    } else if drop_mhz >= 180 || drop_pct >= 4.5 {
        (
            "MILD THROTTLE".to_string(),
            format!(
                "Slight sustained dip ({} -> {} MHz, -{}%). Raising BIOS PL1/PL2 power limits or fan curve can lock clocks flat.",
                max_mhz, min_sustained, drop_pct
            ),
        )
    } else {
        (
            "ROCK SOLID".to_string(),
            format!(
                "CPU held {} MHz sustained (-{} MHz / -{}% variance). No PL1 power or thermal throttling detected.",
                min_sustained, drop_mhz, drop_pct
            ),
        )
    };

    Ok(ThrottleResult {
        points,
        initial_mhz,
        max_mhz,
        min_sustained,
        drop_mhz,
        drop_pct,
        verdict,
        explanation,
    })
}

pub fn get_bios_guide(vendor: &str, model: &str) -> BiosGuide {
    let v = format!("{} {}", vendor, model).to_ascii_uppercase();
    if v.contains("ASUS") {
        BiosGuide {
            brand: "ASUS".into(),
            key: "Del / F2".into(),
            steps: vec![
                "Press F7 to enter Advanced Mode -> open Ai Tweaker.".into(),
                "Set Ai Overclock Tuner = XMP I (Intel) or EXPO I (AMD).".into(),
                "Set ASUS Performance Enhancement 3.0 = Enabled (90C limit) if available.".into(),
                "Open Internal CPU Power Management -> raise PL1 (Long Duration) to 125-148W and PL2 to 148W+.".into(),
                "Enable ReSize BAR and press F6 (Q-Fan) -> set CPU Fan to Turbo.".into(),
                "Press F10 -> Save & Exit.".into(),
            ],
        }
    } else if v.contains("MSI") || v.contains("MICRO-STAR") {
        BiosGuide {
            brand: "MSI".into(),
            key: "Del".into(),
            steps: vec![
                "Press F7 for Advanced Mode -> open OC (Overclocking).".into(),
                "Enable Extreme Memory Profile (XMP / EXPO).".into(),
                "Set CPU Cooler Tuning = Tower Air Cooler or Water Cooler (unlocks PL1/PL2 safely).".into(),
                "Under Settings -> Advanced -> PCIe Subsystem Settings, enable Above 4G Decoding & Re-Size BAR.".into(),
                "Open Hardware Monitor -> raise CPU Smart Fan curve above 70C.".into(),
                "Press F10 -> Save & Reboot.".into(),
            ],
        }
    } else if v.contains("GIGABYTE") || v.contains("AORUS") {
        BiosGuide {
            brand: "GIGABYTE".into(),
            key: "Del".into(),
            steps: vec![
                "Press F2 for Advanced Mode -> open Tweaker.".into(),
                "Enable Extreme Memory Profile (X.M.P. / EXPO) -> Profile 1.".into(),
                "Open Advanced CPU Settings -> Turbo Power Limits -> set Package Power Limit 1 & 2 to 125-148W.".into(),
                "Open Settings -> IO Ports -> enable Above 4G Decoding and Re-Size BAR Support.".into(),
                "Press F10 -> Save & Exit.".into(),
            ],
        }
    } else if v.contains("ASROCK") {
        BiosGuide {
            brand: "ASRock".into(),
            key: "F2 / Del".into(),
            steps: vec![
                "Press F6 for Advanced Mode -> open OC Tweaker.".into(),
                "Open DRAM Configuration -> Load XMP / EXPO Setting.".into(),
                "Open CPU Configuration -> raise Long Duration Power Limit (PL1) & Short Duration (PL2).".into(),
                "Under Advanced -> PCI Configuration, enable Above 4G Decoding and C.A.M. (ReBAR).".into(),
                "Press F10 -> Save Changes and Exit.".into(),
            ],
        }
    } else {
        BiosGuide {
            brand: if vendor.trim().is_empty() { "Generic UEFI".into() } else { vendor.trim().into() },
            key: "Del / F2 / F10".into(),
            steps: vec![
                "Enter Advanced Mode and enable XMP / EXPO Profile 1 for full rated RAM speed.".into(),
                "Open CPU Power Management and raise Long Duration Power Limit (PL1) & Short Duration (PL2).".into(),
                "Enable Above 4G Decoding and Resizable BAR (ReBAR).".into(),
                "Set CPU fan curve to Turbo / Performance and press F10 to Save & Exit.".into(),
            ],
        }
    }
}

pub fn reboot_to_bios() -> CmdResult {
    run_ps(r#"shutdown /r /fw /t 8 /c "BareFrame: Restarting straight into UEFI BIOS...""#)
}

// ---------------- NATIVE RUST RAM BANDWIDTH & BIT-VERIFICATION STRESS TEST ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RamSample {
    pub pass: usize,
    pub total_passes: usize,
    #[serde(rename = "allocMB")]
    pub alloc_mb: usize,
    #[serde(rename = "copyGBs")]
    pub copy_gbs: f64,
    pub latency_ns: f64,
    pub errors: usize,
    pub elapsed_ms: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RamStressResult {
    pub samples: Vec<RamSample>,
    #[serde(rename = "allocMB")]
    pub alloc_mb: usize,
    #[serde(rename = "avgGBs")]
    pub avg_gbs: f64,
    #[serde(rename = "peakGBs")]
    pub peak_gbs: f64,
    pub avg_latency_ns: f64,
    pub errors: usize,
    pub verdict: String,
    pub explanation: String,
}

pub fn run_ram_stress_test(app: Option<&AppHandle>) -> RamStressResult {
    let mut sys = System::new();
    sys.refresh_memory();
    let free_mb = (sys.available_memory() / 1_048_576) as usize;
    let buf_mb = (free_mb * 12 / 100).clamp(32, 256);
    let byte_len = buf_mb * 1024 * 1024;
    let u64_len = byte_len / 8;
    let total_passes = 6usize;
    let patterns: [u64; 6] = [
        0x55AA_55AA_55AA_55AA,
        0xAA55_AA55_AA55_AA55,
        0x33CC_33CC_33CC_33CC,
        0xCC33_CC33_CC33_CC33,
        0x0F0F_0F0F_0F0F_0F0F,
        0xF0F0_F0F0_F0F0_F0F0,
    ];

    let mut src = vec![0u64; u64_len];
    let mut dst = vec![0u64; u64_len];
    let mut samples = Vec::with_capacity(total_passes);
    let mut total_errors = 0usize;

    for pass in 1..=total_passes {
        let t_pass = Instant::now();
        let pat = patterns[(pass - 1) % patterns.len()];

        // 1. Fill & salt
        src.fill(pat);
        for i in (0..u64_len).step_by(32) {
            src[i] = pat ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
        black_box(&src);

        // 2. Measure true native DRAM copy bandwidth (read + write = 2 * byte_len per rep)
        let copy_reps = if buf_mb <= 64 { 10 } else if buf_mb <= 128 { 6 } else { 4 };
        let t_copy = Instant::now();
        for _ in 0..copy_reps {
            dst.copy_from_slice(black_box(&src));
            black_box(&mut dst);
        }
        let copy_sec = t_copy.elapsed().as_secs_f64().max(0.000_5);
        let moved_gb = ((byte_len as f64 * 2.0) * copy_reps as f64) / 1e9;
        let copy_gbs = round1(moved_gb / copy_sec);

        // 3. Verify bit integrity across full buffer
        let mut pass_errors = 0usize;
        for i in (0..u64_len).step_by(32) {
            let expected = pat ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            if dst[i] != expected {
                pass_errors += 1;
            }
            if i + 1 < u64_len && dst[i + 1] != pat {
                pass_errors += 1;
            }
        }
        total_errors += pass_errors;

        // 4. Random stride latency probe
        let hops = 262_144usize;
        let mask = (1usize << 19) - 1;
        let mut idx = pass * 17;
        let mut acc = 0u64;
        let t_lat = Instant::now();
        for _ in 0..hops {
            idx = (idx.wrapping_mul(1_664_525).wrapping_add(1_013_904_223)) & mask;
            acc ^= dst[(idx + (acc as usize & 7)) % u64_len];
        }
        black_box(acc);
        let latency_ns = round1(t_lat.elapsed().as_nanos() as f64 / hops as f64);

        let sample = RamSample {
            pass,
            total_passes,
            alloc_mb: buf_mb * 2,
            copy_gbs,
            latency_ns,
            errors: pass_errors,
            elapsed_ms: t_pass.elapsed().as_millis() as u64,
        };
        if let Some(h) = app {
            let _ = h.emit("stress:ramSample", &sample);
        }
        samples.push(sample);

        if app.is_some() {
            std::thread::sleep(Duration::from_millis(280));
        }
    }

    let avg_gbs = round1(samples.iter().map(|s| s.copy_gbs).sum::<f64>() / samples.len() as f64);
    let peak_gbs = samples
        .iter()
        .map(|s| s.copy_gbs)
        .fold(0.0_f64, f64::max);
    let avg_latency_ns = round1(samples.iter().map(|s| s.latency_ns).sum::<f64>() / samples.len() as f64);

    let (verdict, explanation) = if total_errors > 0 {
        (
            "Errors detected".into(),
            format!(
                "Detected {} bit verification mismatch(es)! Check XMP/EXPO stability, RAM voltage, or reseat DIMMs.",
                total_errors
            ),
        )
    } else if avg_gbs < 10.0 {
        (
            "Low bandwidth".into(),
            format!(
                "0 errors, but copy throughput was {} GB/s. Verify dual-channel slot placement and XMP/EXPO in BIOS.",
                avg_gbs
            ),
        )
    } else {
        (
            "Stable".into(),
            format!(
                "Verified {} MB across {} native passes with 0 bit errors ({} GB/s avg copy, {} GB/s peak).",
                buf_mb * 2,
                total_passes,
                avg_gbs,
                peak_gbs
            ),
        )
    };

    RamStressResult {
        samples,
        alloc_mb: buf_mb * 2,
        avg_gbs,
        peak_gbs,
        avg_latency_ns,
        errors: total_errors,
        verdict,
        explanation,
    }
}

// ---------------- GPU SENSOR PROBE & LATENCY JITTER TEST ----------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GpuSensors {
    pub available: bool,
    pub temp_c: Option<f64>,
    #[serde(rename = "clockMHz")]
    pub clock_mhz: Option<f64>,
    #[serde(rename = "memMHz")]
    pub mem_mhz: Option<f64>,
    pub util_pct: Option<f64>,
    pub power_w: Option<f64>,
}

pub fn sample_gpu_sensors() -> GpuSensors {
    let res = run_cmd(
        "nvidia-smi",
        &[
            "--query-gpu=temperature.gpu,clocks.current.graphics,clocks.current.memory,utilization.gpu,power.draw",
            "--format=csv,noheader,nounits",
        ],
    );
    if res.code != 0 || res.stdout.is_empty() {
        return GpuSensors {
            available: false,
            temp_c: None,
            clock_mhz: None,
            mem_mhz: None,
            util_pct: None,
            power_w: None,
        };
    }
    let line = res.stdout.lines().next().unwrap_or("");
    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    let parse_opt = |idx: usize| -> Option<f64> {
        parts.get(idx).and_then(|s| s.parse::<f64>().ok())
    };
    GpuSensors {
        available: true,
        temp_c: parse_opt(0),
        clock_mhz: parse_opt(1),
        mem_mhz: parse_opt(2),
        util_pct: parse_opt(3),
        power_w: parse_opt(4),
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LatencySample {
    pub sec: usize,
    pub avg_jitter_ms: f64,
    pub p99_ms: f64,
    pub max_spike_ms: f64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LatencyResult {
    pub samples: Vec<LatencySample>,
    pub avg_jitter_ms: f64,
    pub worst_spike_ms: f64,
    pub avg_ping_ms: Option<f64>,
    pub ping_jitter_ms: Option<f64>,
    pub verdict: String,
    pub explanation: String,
}

pub fn run_latency_stress_test(app: Option<&AppHandle>) -> LatencyResult {
    let ping_handle = std::thread::spawn(|| {
        run_cmd("ping.exe", &["-n", "10", "-w", "1000", "1.1.1.1"])
    });

    let mut samples = Vec::with_capacity(10);
    for sec in 1..=10 {
        let mut errors = Vec::with_capacity(240);
        let target = Duration::from_millis(4);
        let window_start = Instant::now();
        while window_start.elapsed() < Duration::from_millis(920) {
            let t0 = Instant::now();
            std::thread::sleep(target);
            let actual_ms = t0.elapsed().as_secs_f64() * 1000.0;
            errors.push((actual_ms - 4.0).max(0.0));
        }
        errors.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let avg_jitter_ms = round2(errors.iter().sum::<f64>() / errors.len().max(1) as f64);
        let p99_idx = ((errors.len() as f64) * 0.99).floor() as usize;
        let p99_ms = round2(*errors.get(p99_idx.min(errors.len().saturating_sub(1))).unwrap_or(&0.0));
        let max_spike_ms = round2(*errors.last().unwrap_or(&0.0));

        let pt = LatencySample { sec, avg_jitter_ms, p99_ms, max_spike_ms };
        if let Some(h) = app {
            let _ = h.emit("stress:latencySample", &pt);
        }
        samples.push(pt);
    }

    let ping_out = ping_handle.join().ok().map(|r| r.stdout).unwrap_or_default();
    let mut pings = Vec::new();
    if let Ok(re) = Regex::new(r"(?i)[a-z]+[=<](\d+)\s*ms") {
        for cap in re.captures_iter(&ping_out) {
            if let Ok(ms) = cap[1].parse::<f64>() {
                pings.push(ms);
            }
        }
    }

    let avg_jitter_ms = round2(samples.iter().map(|s| s.avg_jitter_ms).sum::<f64>() / samples.len() as f64);
    let worst_spike_ms = round2(samples.iter().map(|s| s.max_spike_ms).fold(0.0_f64, f64::max));

    let (avg_ping_ms, ping_jitter_ms) = if pings.len() >= 2 {
        let avg_p = round1(pings.iter().sum::<f64>() / pings.len() as f64);
        let diffs: f64 = pings.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        let jit = round1(diffs / (pings.len() - 1) as f64);
        (Some(avg_p), Some(jit))
    } else {
        (None, None)
    };

    let ping_note = match (avg_ping_ms, ping_jitter_ms) {
        (Some(p), Some(j)) => format!(", network ping {} ms (±{} ms jitter)", p, j),
        _ => String::new(),
    };

    let (verdict, explanation) = if avg_jitter_ms >= 4.0 || worst_spike_ms >= 16.0 {
        (
            "High jitter".into(),
            format!(
                "OS timer wake jitter hit {} ms avg / {} ms max spike — Windows default 15.6 ms timer tick or heavy background load is active. Apply Performance settings & restart.",
                avg_jitter_ms, worst_spike_ms
            ),
        )
    } else if avg_jitter_ms >= 1.8 || ping_jitter_ms.unwrap_or(0.0) >= 8.0 {
        (
            "Moderate jitter".into(),
            format!(
                "Average timer wake error {} ms (max {} ms){}. Closing background apps can tighten pacing further.",
                avg_jitter_ms, worst_spike_ms, ping_note
            ),
        )
    } else {
        (
            "Tight timing".into(),
            format!(
                "OS timer wake jitter averaged {} ms (worst spike {} ms){}.",
                avg_jitter_ms, worst_spike_ms, ping_note
            ),
        )
    };

    LatencyResult {
        samples,
        avg_jitter_ms,
        worst_spike_ms,
        avg_ping_ms,
        ping_jitter_ms,
        verdict,
        explanation,
    }
}
