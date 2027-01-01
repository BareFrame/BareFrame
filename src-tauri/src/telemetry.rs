use chrono::{DateTime, Local, Utc};
use regex::Regex;
use serde::Serialize;
use std::fs;
use std::path::Path;
use crate::util::{local_appdata, round1, round2};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SessionBlock {
    pub file_name: String,
    pub timestamp: String,
    pub date_label: String,
    pub mode: String,
    pub total_frames: u64,
    pub total_time_sec: u64,
    pub avg_frametime_ms: f64,
    pub avg_fps: u64,
    pub pct_over60: f64,
    pub pct_over120: f64,
    pub pct_over144: f64,
    pub pct_under240: f64,
    pub pct_over240: f64,
    pub pct_over360: f64,
    pub pct_over480: f64,
    pub frames_over480: u64,
    pub avg_engine_latency_ms: f64,
    pub avg_work_ms: f64,
    pub gpu_time_ms: f64,
    pub gpu_capacity_fps: u64,
    pub cpu_util_mean: u64,
    pub sys_mem_pct: f64,
    pub bottleneck: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TelemetrySummary {
    pub session_count: usize,
    pub latest_fps: u64,
    pub latest_frametime_ms: f64,
    pub latest_pct_over240: f64,
    pub latest_pct_under240: f64,
    pub latest_frames_over480: u64,
    pub latest_gpu_capacity_fps: u64,
    pub latest_bottleneck: String,
    pub fps_gain_pct: f64,
    pub dip_reduction_pct: f64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryResponse {
    pub installed: bool,
    pub logs_dir: Option<String>,
    pub sessions: Vec<SessionBlock>,
    pub summary: Option<TelemetrySummary>,
}

fn extract_after(chunk: &str, prefix: &str) -> f64 {
    if let Some(pos) = chunk.find(prefix) {
        let rest = &chunk[pos + prefix.len()..];
        let trimmed = rest.trim_start();
        let num_str: String = trimmed
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        num_str.parse::<f64>().unwrap_or(0.0)
    } else {
        0.0
    }
}

fn detect_valorant_ability_mode(raw_before: &str, round_num: u32, total_time: f64) -> Option<String> {
    // Authoritative Unreal Engine GameMode URL in VALORANT's LogMapLoadModel lines:
    // e.g. "?game=/Game/GameModes/HURM/HURMGameMode.HURMGameMode_C"
    // Searching for "?game=/game/gamemodes/" ignores settings JSON dumps like "ShootingRangeSkillTest".
    let lower = raw_before.to_ascii_lowercase();
    if let Some(pos) = lower.rfind("?game=/game/gamemodes/") {
        let end = (pos + 160).min(lower.len());
        let url_slice = &lower[pos..end];
        if url_slice.contains("shootingrange")
            || url_slice.contains("newplayerexperience")
            || url_slice.contains("/deathmatch/")
            || url_slice.contains("deathmatchgamemode")
            || url_slice.contains("gungame")
            || url_slice.contains("escalation")
        {
            return None;
        }
        let mode_name = if url_slice.contains("hurm") || url_slice.contains("teamdeathmatch") {
            "Team Deathmatch (TDM)"
        } else if url_slice.contains("swiftplay") {
            "Swiftplay"
        } else if url_slice.contains("quickbomb") || url_slice.contains("spikerush") {
            "Spike Rush"
        } else if url_slice.contains("premier") {
            "Premier"
        } else if url_slice.contains("competitive") {
            "Competitive"
        } else if url_slice.contains("bomb") {
            // Check nearby queue/matchmaking label for Competitive vs Swiftplay vs Premier vs Unrated
            let q_start = pos.saturating_sub(2000);
            let near = &lower[q_start..pos];
            if near.contains("swiftplay") {
                "Swiftplay"
            } else if near.contains("premier") {
                "Premier"
            } else if near.contains("competitive") {
                "Competitive"
            } else {
                "Unrated / Competitive"
            }
        } else {
            "Unrated / Competitive"
        };
        return Some(if round_num > 0 && mode_name != "Team Deathmatch (TDM)" {
            format!("{} (Rd {})", mode_name, round_num)
        } else {
            mode_name.to_string()
        });
    }

    // Fallback when no ?game= URL is present (e.g. partial log or unit test):
    if round_num > 0 {
        Some(format!("Unrated / Competitive (Rd {})", round_num))
    } else if total_time >= 150.0 {
        Some("Team Deathmatch (TDM)".to_string())
    } else {
        None
    }
}

pub fn parse_val_log_content(raw: &str, file_name: &str, timestamp_iso: &str, date_label: &str) -> Vec<SessionBlock> {
    let mut blocks = Vec::new();
    let marker = "End of Round Perf statistics";
    let round_re = Regex::new(r"Round (\d+) Performance:").ok();
    let mut search_from = 0;

    while let Some(rel_idx) = raw[search_from..].find(marker) {
        let idx = search_from + rel_idx;
        let end_bound = (idx + 4500).min(raw.len());
        // Ensure valid UTF-8 char boundary
        let mut safe_end = end_bound;
        while !raw.is_char_boundary(safe_end) && safe_end > idx {
            safe_end -= 1;
        }
        let slice = &raw[idx..safe_end];
        let chunk = if let Some(rhi) = slice.find("RHI:") {
            let rhi_end = (rhi + 40).min(slice.len());
            let mut se = rhi_end;
            while !slice.is_char_boundary(se) && se > 0 {
                se -= 1;
            }
            &slice[..se]
        } else {
            slice
        };

        let total_frames = extract_after(chunk, "Total Frames:") as u64;
        let total_time = extract_after(chunk, "Total Time(secs):");
        let avg_frametime = extract_after(chunk, "Avg.Frametime (ms):");

        if total_frames >= 3000 && total_time >= 25.0 && avg_frametime > 0.0 {
            let round_num = round_re
                .as_ref()
                .and_then(|re| re.captures(chunk))
                .and_then(|c| c[1].parse::<u32>().ok())
                .unwrap_or(0);

            let Some(mode) = detect_valorant_ability_mode(&raw[..idx], round_num, total_time) else {
                search_from = idx + marker.len();
                continue;
            };

            let gt60 = extract_after(chunk, "Game Thread Frames Over 60 fps:");
            let gt120 = extract_after(chunk, "Game Thread Frames Over 120 fps:");
            let gt144 = extract_after(chunk, "Game Thread Frames Over 144 fps:");
            let gt240 = extract_after(chunk, "Game Thread Frames Over 240 fps:");
            let gt360 = extract_after(chunk, "Game Thread Frames Over 360 fps:");
            let gt480 = extract_after(chunk, "Game Thread Frames Over 480 fps:");
            let gt_under60 = extract_after(chunk, "Game Thread Frames Under 1 fps:")
                + extract_after(chunk, "Game Thread Frames Over 1 fps:")
                + extract_after(chunk, "Game Thread Frames Over 10 fps:")
                + extract_after(chunk, "Game Thread Frames Over 15 fps:")
                + extract_after(chunk, "Game Thread Frames Over 30 fps:");
            let gt_under144 = gt_under60 + gt60 + gt120;

            let over480 = gt480;
            let over360 = gt360 + gt480;
            let over240 = gt240 + over360;
            let over144 = gt144 + over240;
            let over120 = gt120 + over144;
            let over60 = gt60 + over120;
            let under240 = gt144 + gt_under144;
            let gpu_time = extract_after(chunk, "GPU Time(mean):");
            let avg_fps = (1000.0 / avg_frametime).round() as u64;

            let bottleneck = if gpu_time > 0.0 && avg_frametime > gpu_time * 1.45 {
                "CPU-Bound"
            } else if gpu_time > avg_frametime * 0.85 {
                "GPU-Bound"
            } else {
                "Balanced"
            };

            let tf = total_frames as f64;
            blocks.push(SessionBlock {
                file_name: file_name.to_string(),
                timestamp: timestamp_iso.to_string(),
                date_label: date_label.to_string(),
                mode,
                total_frames,
                total_time_sec: total_time.round() as u64,
                avg_frametime_ms: round2(avg_frametime),
                avg_fps,
                pct_over60: round1(((over60 / tf) * 100.0).min(100.0)),
                pct_over120: round1(((over120 / tf) * 100.0).min(100.0)),
                pct_over144: round1(((over144 / tf) * 100.0).min(100.0)),
                pct_under240: round1((under240 / tf) * 100.0),
                pct_over240: round1((over240 / tf) * 100.0),
                pct_over360: round2((over360 / tf) * 100.0),
                pct_over480: round2(((over480 / tf) * 100.0).min(100.0)),
                frames_over480: gt480 as u64,
                avg_engine_latency_ms: round2(extract_after(chunk, "Avg. Engine Latency (ms):")),
                avg_work_ms: round2(extract_after(chunk, "Avg. Work (ms):")),
                gpu_time_ms: round2(gpu_time),
                gpu_capacity_fps: if gpu_time > 0.0 { (1000.0 / gpu_time).round() as u64 } else { 0 },
                cpu_util_mean: extract_after(chunk, "Valorant CPU Util(mean):").round() as u64,
                sys_mem_pct: round1(extract_after(chunk, "System Memory Util(mean):")),
                bottleneck: bottleneck.to_string(),
            });
        }

        search_from = idx + marker.len();
    }

    blocks
}

pub fn get_valorant_telemetry() -> TelemetryResponse {
    let logs_dir = local_appdata().join("VALORANT").join("Saved").join("Logs");
    if !logs_dir.exists() {
        return TelemetryResponse {
            installed: false,
            logs_dir: None,
            sessions: vec![],
            summary: None,
        };
    }

    let mut files: Vec<_> = fs::read_dir(&logs_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if lower.starts_with("shootergame") && lower.ends_with(".log") {
                let meta = entry.metadata().ok()?;
                let mtime = meta.modified().ok()?;
                Some((name, entry.path(), mtime))
            } else {
                None
            }
        })
        .collect();

    files.sort_by_key(|x| x.2);
    if files.len() > 10 {
        files = files.split_off(files.len() - 10);
    }

    let mut sessions = Vec::new();
    for (name, full_path, mtime) in files {
        if let Ok(raw) = fs::read_to_string(&full_path) {
            let dt_utc: DateTime<Utc> = mtime.into();
            let dt_local: DateTime<Local> = mtime.into();
            let iso = dt_utc.to_rfc3339();
            let label = dt_local.format("%b %-d, %I:%M %p").to_string();
            let blocks = parse_val_log_content(&raw, Path::new(&name).to_str().unwrap_or(&name), &iso, &label);
            if let Some(best) = blocks.into_iter().max_by_key(|b| b.total_frames) {
                sessions.push(best);
            }
        }
    }

    let summary = if let (Some(first), Some(latest)) = (sessions.first(), sessions.last()) {
        let fps_gain_pct = if first.avg_fps > 0 {
            round1(((latest.avg_fps as f64 - first.avg_fps as f64) / first.avg_fps as f64) * 100.0)
        } else {
            0.0
        };
        let dip_reduction_pct = if first.pct_under240 > 0.0 {
            round1(((first.pct_under240 - latest.pct_under240) / first.pct_under240) * 100.0)
        } else {
            0.0
        };
        Some(TelemetrySummary {
            session_count: sessions.len(),
            latest_fps: latest.avg_fps,
            latest_frametime_ms: latest.avg_frametime_ms,
            latest_pct_over240: latest.pct_over240,
            latest_pct_under240: latest.pct_under240,
            latest_frames_over480: latest.frames_over480,
            latest_gpu_capacity_fps: latest.gpu_capacity_fps,
            latest_bottleneck: latest.bottleneck.clone(),
            fps_gain_pct,
            dip_reduction_pct,
        })
    } else {
        None
    };

    TelemetryResponse {
        installed: true,
        logs_dir: Some(logs_dir.to_string_lossy().to_string()),
        sessions,
        summary,
    }
}
