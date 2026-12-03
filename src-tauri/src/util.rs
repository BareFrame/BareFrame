use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use regex::Regex;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
static PS_SCRIPT_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(serde::Serialize, Clone, Debug)]
pub struct CmdResult {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

pub fn hidden_cmd(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn run_cmd(program: &str, args: &[&str]) -> CmdResult {
    match hidden_cmd(program).args(args).output() {
        Ok(Output { stdout, stderr, status }) => CmdResult {
            stdout: String::from_utf8_lossy(&stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&stderr).trim().to_string(),
            code: status.code().unwrap_or(-1),
        },
        Err(e) => CmdResult {
            stdout: String::new(),
            stderr: e.to_string(),
            code: -1,
        },
    }
}

/// Safe Win32 ShellExecuteW URI opener (avoids cmd.exe `&` parsing bugs on query strings).
pub fn open_shell_uri(uri: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let mut target: Vec<u16> = uri.encode_utf16().collect();
    target.push(0);
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn write_private_ps_script(script: &str) -> Result<PathBuf, String> {
    use std::io::Write;
    let runtime_dir = bareframe_local_dir().join("runtime");
    fs::create_dir_all(&runtime_dir).map_err(|e| e.to_string())?;

    let seq = PS_SCRIPT_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let script_path = runtime_dir.join(format!("bf-{}-{}-{}.ps1", std::process::id(), nanos, seq));

    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(b"$ProgressPreference = 'SilentlyContinue'\r\n");
    bytes.extend_from_slice(script.as_bytes());

    // Atomic create_new prevents symlink or TOCTOU tampering
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&script_path)
        .map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
    f.flush().map_err(|e| e.to_string())?;
    Ok(script_path)
}

pub fn run_ps(script: &str) -> CmdResult {
    let script_path = match write_private_ps_script(script) {
        Ok(p) => p,
        Err(e) => {
            return CmdResult {
                stdout: String::new(),
                stderr: e,
                code: -1,
            };
        }
    };

    let path_str = script_path.to_string_lossy().to_string();
    let res = run_cmd(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &path_str,
        ],
    );
    let _ = fs::remove_file(&script_path);
    res
}

/// Runs a single batched PowerShell script and streams stdout lines in real time (~10x faster than N spawns).
pub fn run_ps_streaming<F: FnMut(&str)>(script: &str, mut on_line: F) -> CmdResult {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    let script_path = match write_private_ps_script(script) {
        Ok(p) => p,
        Err(e) => {
            return CmdResult {
                stdout: String::new(),
                stderr: e,
                code: -1,
            };
        }
    };

    let path_str = script_path.to_string_lossy().to_string();
    let mut child = match hidden_cmd("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &path_str,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_file(&script_path);
            return CmdResult {
                stdout: String::new(),
                stderr: e.to_string(),
                code: -1,
            };
        }
    };

    let stderr_handle = child.stderr.take().map(|err_pipe| {
        std::thread::spawn(move || {
            let reader = BufReader::new(err_pipe);
            reader
                .lines()
                .map_while(Result::ok)
                .collect::<Vec<_>>()
                .join("\n")
        })
    });

    let mut all_stdout = Vec::new();
    if let Some(out_pipe) = child.stdout.take() {
        let reader = BufReader::new(out_pipe);
        for line in reader.lines().map_while(Result::ok) {
            on_line(&line);
            all_stdout.push(line);
        }
    }

    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
    let stderr = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let _ = fs::remove_file(&script_path);

    CmdResult {
        stdout: all_stdout.join("\n"),
        stderr,
        code,
    }
}

/// Fast native Win32 token check for Administrator elevation (~5 microseconds).
pub fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

pub fn user_home() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Public"))
}

pub fn local_appdata() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| user_home().join("AppData").join("Local"))
}

pub fn bareframe_local_dir() -> PathBuf {
    local_appdata().join("BareFrame")
}

pub fn backup_root() -> PathBuf {
    user_home().join("Documents").join("BareFrame").join("backups")
}

/// Native multi-drive Steam library discovery via libraryfolders.vdf
pub fn discover_steam_roots() -> Vec<PathBuf> {
    let mut roots = vec![
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"C:\Program Files\Steam"),
        PathBuf::from(r"D:\SteamLibrary"),
        PathBuf::from(r"E:\SteamLibrary"),
    ];

    let vdf = PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf");
    if let Ok(txt) = fs::read_to_string(&vdf) {
        if let Ok(re) = Regex::new(r#""path"\s+"([^"]+)""#) {
            for cap in re.captures_iter(&txt) {
                let raw = cap[1].replace(r"\\", r"\");
                let p = PathBuf::from(&raw);
                if !raw.is_empty() && !roots.contains(&p) {
                    roots.push(p);
                }
            }
        }
    }
    roots
}

pub fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}
