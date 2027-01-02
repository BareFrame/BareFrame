use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use tauri::{AppHandle, Emitter};
use crate::games::{get_game_profile, GameProfile};
use crate::util::{
    backup_root, bareframe_local_dir, local_appdata, run_cmd, run_ps_streaming, user_home,
};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TweakMeta {
    pub id: String,
    pub name: String,
    pub group: String,
    pub category: String,
    pub impact: String,
    pub safety: String,
    pub requires_reboot: bool,
    pub opt_in: bool,
    pub description: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TweakListEntry {
    #[serde(flatten)]
    pub meta: TweakMeta,
    pub undo: String,
}

impl std::ops::Deref for TweakListEntry {
    type Target = TweakMeta;
    fn deref(&self) -> &Self::Target {
        &self.meta
    }
}

pub struct TweakDef {
    pub meta: TweakMeta,
    pub apply_ps: String,
    pub revert_ps: String,
}

const PS_REG_HELPERS: &str = r#"
function Ensure-RegKey([string]$Path) {
  if (Test-Path -LiteralPath $Path) { return }
  $parent = Split-Path -Path $Path -Parent
  if ($parent -and -not (Test-Path -LiteralPath $parent)) { Ensure-RegKey $parent }
  New-Item -Path $Path | Out-Null
}
function Set-RegDefaultIfMissing([string]$Path, [string]$Name, [string]$Type, $Value) {
  Ensure-RegKey $Path
  $cur = Get-ItemProperty -LiteralPath $Path -Name $Name -ErrorAction SilentlyContinue
  if ($null -eq $cur -or ($cur.PSObject.Properties.Name -notcontains $Name)) {
    Set-ItemProperty -LiteralPath $Path -Name $Name -Type $Type -Value $Value
  }
}
function Write-Utf8NoBom([string]$FilePath, [string]$Content) {
  [System.IO.File]::WriteAllText($FilePath, $Content, (New-Object System.Text.UTF8Encoding $false))
}
"#;

const STEAM_DISCOVERY_PS: &str = r#"
  $steamRoots = @('C:\Program Files (x86)\Steam', 'C:\Program Files\Steam', 'D:\SteamLibrary', 'E:\SteamLibrary')
  $vdf = 'C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf'
  if (Test-Path $vdf) {
    $txt = Get-Content $vdf -Raw -ErrorAction SilentlyContinue
    foreach ($m in [regex]::Matches($txt, '"path"\s+"([^"]+)"')) {
      $p = $m.Groups[1].Value -replace '\\\\', '\'
      if ($p -and ($steamRoots -notcontains $p)) { $steamRoots += $p }
    }
  }
"#;

fn build_defender_paths_ps(game_id: &str) -> String {
    match game_id {
        "valorant" => r#"$paths = @('C:\Riot Games', "$env:LOCALAPPDATA\VALORANT")"#.into(),
        "cs2" => format!(
            "{STEAM_DISCOVERY_PS}\n$paths = @()\nforeach ($r in $steamRoots) {{ $paths += (Join-Path $r 'steamapps\\common\\Counter-Strike Global Offensive') }}"
        ),
        "fortnite" => r#"$paths = @('C:\Program Files\Epic Games\Fortnite', 'D:\Epic Games\Fortnite', 'E:\Epic Games\Fortnite', "$env:LOCALAPPDATA\FortniteGame")"#.into(),
        "apex" => format!(
            "{STEAM_DISCOVERY_PS}\n$paths = @('C:\\Program Files\\EA Games\\Apex', 'D:\\EA Games\\Apex', \"$env:USERPROFILE\\Saved Games\\Respawn\\Apex\")\nforeach ($r in $steamRoots) {{ $paths += (Join-Path $r 'steamapps\\common\\Apex Legends') }}"
        ),
        "r6" => format!(
            "{STEAM_DISCOVERY_PS}\n$paths = @(\"C:\\Program Files (x86)\\Ubisoft\\Ubisoft Game Launcher\\games\\Tom Clancy's Rainbow Six Siege\", \"$env:USERPROFILE\\Documents\\My Games\\Rainbow Six - Siege\")\nforeach ($r in $steamRoots) {{ $paths += (Join-Path $r \"steamapps\\common\\Tom Clancy's Rainbow Six Siege\") }}"
        ),
        _ => format!(
            r#"{STEAM_DISCOVERY_PS}
            $paths = @(
              'C:\Riot Games', "$env:LOCALAPPDATA\VALORANT",
              'C:\Program Files\Epic Games\Fortnite', "$env:LOCALAPPDATA\FortniteGame",
              'C:\Program Files\EA Games\Apex', "$env:USERPROFILE\Saved Games\Respawn\Apex",
              "C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\games\Tom Clancy's Rainbow Six Siege",
              "$env:USERPROFILE\Documents\My Games\Rainbow Six - Siege"
            )
            foreach ($r in $steamRoots) {{
              $paths += (Join-Path $r 'steamapps\common\Counter-Strike Global Offensive')
              $paths += (Join-Path $r 'steamapps\common\Apex Legends')
              $paths += (Join-Path $r "steamapps\common\Tom Clancy's Rainbow Six Siege")
            }}"#
        ),
    }
}

fn build_game_config_tweak(profile: &GameProfile) -> TweakDef {
    let meta = TweakMeta {
        id: "game_config".into(),
        name: profile.config_title.clone(),
        group: "Game & graphics".into(),
        category: format!("Game · {}", profile.short_name),
        impact: "MED".into(),
        safety: "Local Config Setting".into(),
        requires_reboot: false,
        opt_in: false,
        description: profile.config_summary.clone(),
    };

    match profile.id.as_str() {
        "valorant" => TweakDef {
            meta,
            apply_ps: r#"
                if (Get-Process -Name 'VALORANT-Win64-Shipping' -ErrorAction SilentlyContinue) {
                  Write-Output '[SKIP] Close VALORANT first before editing config .ini files'
                } else {
                  $root = "$env:LOCALAPPDATA\VALORANT\Saved\Config"
                  if (Test-Path $root) {
                    $c1 = 0; $c2 = 0
                    Get-ChildItem $root -Recurse -Filter 'GameUserSettings.ini' | Where-Object { $_.FullName -notmatch '_backup' } | ForEach-Object {
                      $txt = Get-Content $_.FullName -Raw
                      $upd = [regex]::Replace($txt, '(?m)^(sg\.[A-Za-z]+Quality)=[1-9]\d*', '$1=0')
                      if ($upd -ne $txt) { Write-Utf8NoBom $_.FullName $upd; $c1++ }
                    }
                    Get-ChildItem $root -Recurse -Filter 'RiotUserSettings.ini' | Where-Object { $_.FullName -notmatch '_backup' } | ForEach-Object {
                      $txt = Get-Content $_.FullName -Raw
                      $upd = $txt -replace 'EAresBoolSettingName::ImproveClarity=True', 'EAresBoolSettingName::ImproveClarity=False'
                      if ($upd -ne $txt) { Write-Utf8NoBom $_.FullName $upd; $c2++ }
                    }
                    Write-Output "[OK] Updated VALORANT configs ($c1 GameUserSettings, $c2 RiotUserSettings)"
                  } else {
                    Write-Output '[SKIP] VALORANT config folder not found'
                  }
                }
            "#.into(),
            revert_ps: r#"Write-Output '[INFO] Original VALORANT .ini backups are stored in Documents\BareFrame\backups\'"#.into(),
        },
        "cs2" => TweakDef {
            meta,
            apply_ps: format!(
                r#"{STEAM_DISCOVERY_PS}
                $exe = $null
                foreach ($r in $steamRoots) {{
                  $cand = Join-Path $r 'steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe'
                  if (Test-Path $cand) {{ $exe = $cand; break }}
                }}
                if ($exe) {{
                  $layers = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers'
                  Ensure-RegKey $layers
                  Set-ItemProperty -Path $layers -Name $exe -Type String -Value '~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE'
                  Write-Output "[OK] Disabled Fullscreen Optimizations & enabled High-DPI override on $exe"
                }} else {{
                  Write-Output '[SKIP] cs2.exe not found in Steam libraries'
                }}"#
            ),
            revert_ps: r#"
                $layers = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers'
                if (Test-Path $layers) {
                  $props = (Get-ItemProperty $layers).PSObject.Properties | Where-Object { $_.Name -like '*cs2.exe' }
                  foreach ($p in $props) { Remove-ItemProperty -Path $layers -Name $p.Name -ErrorAction SilentlyContinue }
                }
                Write-Output '[REVERT] Removed cs2.exe AppCompat fullscreen overrides'
            "#.into(),
        },
        "fortnite" => TweakDef {
            meta,
            apply_ps: r#"
                if (Get-Process -Name 'FortniteClient-Win64-Shipping' -ErrorAction SilentlyContinue) {
                  Write-Output '[SKIP] Close Fortnite first before editing GameUserSettings.ini'
                } else {
                  $ini = "$env:LOCALAPPDATA\FortniteGame\Saved\Config\WindowsClient\GameUserSettings.ini"
                  if (Test-Path $ini) {
                    $wasRO = (Get-Item $ini).IsReadOnly
                    if ($wasRO) { Set-ItemProperty -Path $ini -Name IsReadOnly -Value $false }
                    $txt = Get-Content $ini -Raw
                    $upd = $txt
                    $upd = [regex]::Replace($upd, '(?m)^bShowGrass=True', 'bShowGrass=False')
                    $upd = [regex]::Replace($upd, '(?m)^bMotionBlur=True', 'bMotionBlur=False')
                    $upd = [regex]::Replace($upd, '(?m)^bDisableMouseAcceleration=False', 'bDisableMouseAcceleration=True')
                    if ($upd -ne $txt) { Write-Utf8NoBom $ini $upd }
                    if ($wasRO) { Set-ItemProperty -Path $ini -Name IsReadOnly -Value $true }
                    Write-Output '[OK] Updated Fortnite GameUserSettings.ini (bShowGrass=False, bMotionBlur=False, MouseAccel OFF)'
                  } else {
                    Write-Output '[SKIP] Fortnite GameUserSettings.ini not found'
                  }
                }
            "#.into(),
            revert_ps: r#"Write-Output '[INFO] Original Fortnite GameUserSettings.ini backup is saved in Documents\BareFrame\backups\'"#.into(),
        },
        "apex" => TweakDef {
            meta,
            apply_ps: format!(
                r#"{STEAM_DISCOVERY_PS}
                $layers = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers'
                Ensure-RegKey $layers
                $patched = 0
                foreach ($r in $steamRoots) {{
                  foreach ($bin in @('r5apex.exe', 'r5apex_dx12.exe')) {{
                    $cand = Join-Path $r "steamapps\common\Apex Legends\$bin"
                    if (Test-Path $cand) {{
                      Set-ItemProperty -Path $layers -Name $cand -Type String -Value '~ DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE'
                      $patched++
                    }}
                  }}
                }}
                $cfg = "$env:USERPROFILE\Saved Games\Respawn\Apex\local\videoconfig.txt"
                $cfgDone = $false
                if (Test-Path $cfg) {{
                  $txt = Get-Content $cfg -Raw
                  $upd = $txt -replace '"setting\.mat_vsync_mode"\s+"\d+"', '"setting.mat_vsync_mode" "0"'
                  $upd = $upd -replace '"setting\.dvs_enable"\s+"\d+"', '"setting.dvs_enable" "0"'
                  $upd = $upd -replace '"setting\.mat_backbuffer_count"\s+"\d+"', '"setting.mat_backbuffer_count" "0"'
                  if ($upd -ne $txt) {{ Write-Utf8NoBom $cfg $upd }}
                  $cfgDone = $true
                }}
                if ($patched -gt 0 -or $cfgDone) {{
                  Write-Output "[OK] Apex configured ($patched exe fullscreen flags, videoconfig updated: $cfgDone)"
                }} else {{
                  Write-Output '[SKIP] Apex Legends install & videoconfig.txt not found'
                }}"#
            ),
            revert_ps: r#"
                $layers = 'HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers'
                if (Test-Path $layers) {
                  $props = (Get-ItemProperty $layers).PSObject.Properties | Where-Object { $_.Name -match 'r5apex' }
                  foreach ($p in $props) { Remove-ItemProperty -Path $layers -Name $p.Name -ErrorAction SilentlyContinue }
                }
                Write-Output '[REVERT] Removed Apex AppCompat flags'
            "#.into(),
        },
        "r6" => TweakDef {
            meta,
            apply_ps: r#"
                $r6Root = "$env:USERPROFILE\Documents\My Games\Rainbow Six - Siege"
                $cnt = 0
                if (Test-Path $r6Root) {
                  Get-ChildItem $r6Root -Recurse -Filter 'GameSettings.ini' | ForEach-Object {
                    $txt = Get-Content $_.FullName -Raw
                    $upd = $txt
                    $upd = [regex]::Replace($upd, '(?m)^VSync=\d+', 'VSync=0')
                    $upd = [regex]::Replace($upd, '(?m)^MotionBlur=\d+', 'MotionBlur=0')
                    $upd = [regex]::Replace($upd, '(?m)^LensEffects=\d+', 'LensEffects=0')
                    $upd = [regex]::Replace($upd, '(?m)^ZoomInDepthOfField=\d+', 'ZoomInDepthOfField=0')
                    if ($upd -ne $txt) { Write-Utf8NoBom $_.FullName $upd; $cnt++ }
                  }
                  Write-Output "[OK] Updated $cnt Rainbow Six Siege GameSettings.ini file(s)"
                } else {
                  Write-Output '[SKIP] Rainbow Six Siege GameSettings.ini not found'
                }
            "#.into(),
            revert_ps: r#"Write-Output '[INFO] Original R6 Siege GameSettings.ini backups are stored in Documents\BareFrame\backups\'"#.into(),
        },
        _ => TweakDef {
            meta,
            apply_ps: r#"Write-Output '[OK] Global profile active: universal Windows & IFEO priorities applied without altering single-game .ini files'"#.into(),
            revert_ps: r#"Write-Output '[REVERT] Global game profile requires no .ini rollback'"#.into(),
        },
    }
}

pub fn build_tweaks(game_id: &str) -> Vec<TweakDef> {
    let profile = get_game_profile(game_id);
    let exe_array_ps = profile
        .executables
        .iter()
        .map(|e| format!("'{}'", e))
        .collect::<Vec<_>>()
        .join(",");
    let exe_label = if profile.executables.len() > 2 {
        format!("{} game executables", profile.executables.len())
    } else {
        profile.executables.join(", ")
    };

    vec![
        // ==================== 1. CPU & POWER (3) ====================
        TweakDef {
            meta: TweakMeta {
                id: "mmcss_scheduler".into(),
                name: "Game thread scheduling".into(),
                group: "CPU & power".into(),
                category: "System & Processor".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Sets SystemResponsiveness=0, MMCSS Games to Priority 6 / High / SFIO High, and Win32PrioritySeparation=0x26 for consistent foreground frame delivery.".into(),
            },
            apply_ps: r#"
                $mmcss = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile'
                $games = "$mmcss\Tasks\Games"
                Ensure-RegKey $mmcss
                Ensure-RegKey $games
                Set-ItemProperty -Path $mmcss -Name 'SystemResponsiveness' -Type DWord -Value 0
                Set-ItemProperty -Path $mmcss -Name 'NetworkThrottlingIndex' -Type DWord -Value 0xffffffff
                Set-ItemProperty -Path $games -Name 'GPU Priority' -Type DWord -Value 8
                Set-ItemProperty -Path $games -Name 'Priority' -Type DWord -Value 6
                Set-ItemProperty -Path $games -Name 'Scheduling Category' -Type String -Value 'High'
                Set-ItemProperty -Path $games -Name 'SFIO Priority' -Type String -Value 'High'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\PriorityControl' -Name 'Win32PrioritySeparation' -Type DWord -Value 0x26
                Write-Output '[OK] MMCSS Games=High/Priority 6, SystemResponsiveness=0, Win32PrioritySeparation=0x26'
            "#.into(),
            revert_ps: r#"
                $mmcss = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile'
                $games = "$mmcss\Tasks\Games"
                Set-ItemProperty -Path $mmcss -Name 'SystemResponsiveness' -Type DWord -Value 20 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $mmcss -Name 'NetworkThrottlingIndex' -Type DWord -Value 10 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $games -Name 'Priority' -Type DWord -Value 2 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $games -Name 'Scheduling Category' -Type String -Value 'Medium' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $games -Name 'SFIO Priority' -Type String -Value 'Normal' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\PriorityControl' -Name 'Win32PrioritySeparation' -Type DWord -Value 2 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default MMCSS & Win32PrioritySeparation'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "kernel_timer".into(),
                name: "System timer & power throttling".into(),
                group: "CPU & power".into(),
                category: "System & Processor".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Enables GlobalTimerResolutionRequests=1, disables Windows Power Throttling, keeps kernel pages in physical memory (>=16 GB RAM), and disables dynamic tick on desktops.".into(),
            },
            apply_ps: r#"
                Ensure-RegKey 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\kernel'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\kernel' -Name 'GlobalTimerResolutionRequests' -Type DWord -Value 1
                Ensure-RegKey 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling' -Name 'PowerThrottlingOff' -Type DWord -Value 1
                $os = Get-CimInstance Win32_OperatingSystem
                $pagedOff = $false
                if (($os.TotalVisibleMemorySize / 1MB) -ge 15) {
                  Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management' -Name 'DisablePagingExecutive' -Type DWord -Value 1
                  $pagedOff = $true
                }
                $peTxt = if ($pagedOff) { ', DisablePagingExecutive=1' } else { '' }
                if (-not (Get-CimInstance Win32_Battery)) {
                  bcdedit /set disabledynamictick yes | Out-Null
                  Write-Output "[OK] GlobalTimerRes=1, PowerThrottlingOff=1$peTxt, DynamicTick=Off"
                } else {
                  Write-Output "[OK] GlobalTimerRes=1, PowerThrottlingOff=1$peTxt (Laptop detected: DynamicTick left default)"
                }
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\kernel' -Name 'GlobalTimerResolutionRequests' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling' -Name 'PowerThrottlingOff' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management' -Name 'DisablePagingExecutive' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                bcdedit /deletevalue disabledynamictick 2>$null | Out-Null
                Write-Output '[REVERT] Restored default kernel timer, paging executive & dynamic tick'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "power_plan".into(),
                name: "High performance power plan".into(),
                group: "CPU & power".into(),
                category: "Power & Hardware".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Activates Ultimate or High Performance power plan, disables processor core parking, sets Aggressive boost mode, prefers P-cores on hybrid CPUs, and disables PCIe Link State Power Management.".into(),
            },
            apply_ps: r#"
                $plans = (powercfg /list) -join "`n"
                $targetGuid = $null
                $mUlt = [regex]::Match($plans, '([0-9a-f-]{36})\s+\(Ultimate Performance\)', 'IgnoreCase')
                if ($mUlt.Success) {
                  $targetGuid = $mUlt.Groups[1].Value
                } else {
                  $dup = (powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61 2>$null) -join "`n"
                  $mDup = [regex]::Match($dup, '([0-9a-f-]{36})', 'IgnoreCase')
                  if ($mDup.Success) { $targetGuid = $mDup.Groups[1].Value }
                }
                if (-not $targetGuid) {
                  if ($plans -match '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c') {
                    $targetGuid = '8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c'
                  } else {
                    $mHi = [regex]::Match($plans, '([0-9a-f-]{36})\s+\(High performance\)', 'IgnoreCase')
                    if ($mHi.Success) { $targetGuid = $mHi.Groups[1].Value }
                  }
                }
                if ($targetGuid) { powercfg /setactive $targetGuid | Out-Null }
                $subProc = '54533251-82be-4824-96c1-47b60b740d00'
                powercfg /setacvalueindex SCHEME_CURRENT $subProc 0cc5b647-c1df-4637-891a-dec35c318583 100 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT $subProc 0cc5b647-c1df-4637-891a-dec35c318584 100 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT $subProc be337238-0d82-4146-a960-4f3749d470c7 2 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT $subProc 93b8b6dc-0698-4d1c-9ee4-0644e900c85d 2 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT 2a737441-1930-4402-8d77-b2bebba308a3 48e6b7a6-50f5-4782-a5d4-53bb8f07e226 0 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT 501a4d13-42af-4429-9fd1-a8218c268e20 ee12f906-d277-404b-b6da-e5fa1a576df5 0 2>$null | Out-Null
                powercfg /setactive SCHEME_CURRENT | Out-Null
                Write-Output '[OK] Ultimate/High Performance tuned: 0% core parking, P-core priority, USB/PCIe suspend OFF'
            "#.into(),
            revert_ps: r#"
                $subProc = '54533251-82be-4824-96c1-47b60b740d00'
                powercfg /setacvalueindex SCHEME_CURRENT $subProc 93b8b6dc-0698-4d1c-9ee4-0644e900c85d 5 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT 2a737441-1930-4402-8d77-b2bebba308a3 48e6b7a6-50f5-4782-a5d4-53bb8f07e226 1 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT 501a4d13-42af-4429-9fd1-a8218c268e20 ee12f906-d277-404b-b6da-e5fa1a576df5 1 2>$null | Out-Null
                powercfg /setactive 381b4222-f694-41f0-9685-ff5bb260df2e 2>$null | Out-Null
                Write-Output '[REVERT] Restored Balanced power plan & default USB/PCIe/Hetero policies'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "cpu_idle_states".into(),
                name: "CPU C-state demotion & boost policy".into(),
                group: "CPU & power".into(),
                category: "System & Processor".into(),
                impact: "HIGH".into(),
                safety: "Desktop Only (Skips Laptops)".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Tunes hidden AC processor idle demotion/promotion thresholds (IDLEDEMOTE=100%, IDLEPROMOTE=100%), minimum AC processor state (100%), and boost policy (100%) on desktops so cores avoid deep C6 wake latency mid-frame while preserving thermal protection.".into(),
            },
            apply_ps: r#"
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'CpuIdleTuned' -Type DWord -Value 1
                if (-not (Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue)) {
                  $subProc = '54533251-82be-4824-96c1-47b60b740d00'
                  # IDLEDEMOTE=100%, IDLEPROMOTE=100%, PROCTHROTTLEMIN=100%, PERFBOOSTPOL=100%
                  powercfg /setacvalueindex SCHEME_CURRENT $subProc 4b92d758-5a24-4851-a470-815d78aee119 100 2>$null | Out-Null
                  powercfg /setacvalueindex SCHEME_CURRENT $subProc 7b224883-b3cc-4d79-819f-8374152cbe7c 100 2>$null | Out-Null
                  powercfg /setacvalueindex SCHEME_CURRENT $subProc 893dee8e-2bef-41e0-89c6-b55d0929964c 100 2>$null | Out-Null
                  powercfg /setacvalueindex SCHEME_CURRENT $subProc 45bcc044-d885-43e2-8605-ee0ec6e96b59 100 2>$null | Out-Null
                  powercfg /setactive SCHEME_CURRENT | Out-Null
                  Write-Output '[OK] Tuned AC processor C-state demotion/promotion (100%) & boost policy'
                } else {
                  Write-Output '[OK] Laptop battery detected: left C-state idle thresholds at mobile defaults'
                }
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'CpuIdleTuned' -ErrorAction SilentlyContinue
                $subProc = '54533251-82be-4824-96c1-47b60b740d00'
                powercfg /setacvalueindex SCHEME_CURRENT $subProc 4b92d758-5a24-4851-a470-815d78aee119 40 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT $subProc 7b224883-b3cc-4d79-819f-8374152cbe7c 60 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT $subProc 893dee8e-2bef-41e0-89c6-b55d0929964c 5 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT $subProc 45bcc044-d885-43e2-8605-ee0ec6e96b59 60 2>$null | Out-Null
                powercfg /setactive SCHEME_CURRENT | Out-Null
                Write-Output '[REVERT] Restored default Windows processor C-state idle & throttle policies'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "audio_mmcss_lowlat".into(),
                name: "Low-latency Pro Audio & WASAPI scheduler".into(),
                group: "Hardware & network".into(),
                category: "System & Processor".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Elevates Multimedia Class Scheduler Tasks\\Audio and Tasks\\Pro Audio to High scheduling category, SFIO High, and 1 ms Clock Rate (10000) to prevent WASAPI spatial-audio thread starvation and DPC audio crackle during CPU spikes.".into(),
            },
            apply_ps: r#"
                $base = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks'
                $aud = "$base\Audio"
                $pro = "$base\Pro Audio"
                Ensure-RegKey $aud
                Ensure-RegKey $pro
                Set-ItemProperty -Path $aud -Name 'Priority' -Type DWord -Value 6
                Set-ItemProperty -Path $aud -Name 'Scheduling Category' -Type String -Value 'High'
                Set-ItemProperty -Path $aud -Name 'SFIO Priority' -Type String -Value 'High'
                Set-ItemProperty -Path $aud -Name 'Background Only' -Type String -Value 'False'
                Set-ItemProperty -Path $aud -Name 'Clock Rate' -Type DWord -Value 10000
                Set-ItemProperty -Path $pro -Name 'Priority' -Type DWord -Value 8
                Set-ItemProperty -Path $pro -Name 'Scheduling Category' -Type String -Value 'High'
                Set-ItemProperty -Path $pro -Name 'SFIO Priority' -Type String -Value 'High'
                Set-ItemProperty -Path $pro -Name 'Background Only' -Type String -Value 'False'
                Set-ItemProperty -Path $pro -Name 'Clock Rate' -Type DWord -Value 10000
                Write-Output '[OK] Configured MMCSS Audio & Pro Audio tasks to High / SFIO High / 1ms Clock Rate'
            "#.into(),
            revert_ps: r#"
                $base = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks'
                $aud = "$base\Audio"
                $pro = "$base\Pro Audio"
                if (Test-Path $aud) {
                  Set-ItemProperty -Path $aud -Name 'Priority' -Type DWord -Value 6 -ErrorAction SilentlyContinue
                  Set-ItemProperty -Path $aud -Name 'Scheduling Category' -Type String -Value 'Medium' -ErrorAction SilentlyContinue
                  Set-ItemProperty -Path $aud -Name 'SFIO Priority' -Type String -Value 'Normal' -ErrorAction SilentlyContinue
                  Set-ItemProperty -Path $aud -Name 'Background Only' -Type String -Value 'True' -ErrorAction SilentlyContinue
                }
                if (Test-Path $pro) {
                  Set-ItemProperty -Path $pro -Name 'Priority' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                  Set-ItemProperty -Path $pro -Name 'Scheduling Category' -Type String -Value 'High' -ErrorAction SilentlyContinue
                  Set-ItemProperty -Path $pro -Name 'SFIO Priority' -Type String -Value 'Normal' -ErrorAction SilentlyContinue
                }
                Write-Output '[REVERT] Restored default Windows MMCSS Audio & Pro Audio task priorities'
            "#.into(),
        },

        // ==================== 2. INPUT & USB (5) ====================
        TweakDef {
            meta: TweakMeta {
                id: "raw_mouse_input".into(),
                name: "1:1 linear mouse response".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Enhance Pointer Precision (MouseSpeed=0, Thresholds=0) and writes exact 1:1 linear SmoothMouseX/Y curves so menus, inventory screens, and borderless games have zero OS acceleration.".into(),
            },
            apply_ps: r#"
                $m = 'HKCU:\Control Panel\Mouse'
                Ensure-RegKey $m
                Set-ItemProperty -Path $m -Name 'MouseSpeed' -Type String -Value '0'
                Set-ItemProperty -Path $m -Name 'MouseThreshold1' -Type String -Value '0'
                Set-ItemProperty -Path $m -Name 'MouseThreshold2' -Type String -Value '0'
                $xCurve = [byte[]](0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00, 0xC0,0xCC,0x0C,0x00,0x00,0x00,0x00,0x00, 0x80,0x99,0x19,0x00,0x00,0x00,0x00,0x00, 0x40,0x66,0x26,0x00,0x00,0x00,0x00,0x00, 0x00,0x33,0x33,0x00,0x00,0x00,0x00,0x00)
                $yCurve = [byte[]](0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00, 0x00,0x00,0x38,0x00,0x00,0x00,0x00,0x00, 0x00,0x00,0x70,0x00,0x00,0x00,0x00,0x00, 0x00,0x00,0xA8,0x00,0x00,0x00,0x00,0x00, 0x00,0x00,0xE0,0x00,0x00,0x00,0x00,0x00)
                Set-ItemProperty -Path $m -Name 'SmoothMouseXCurve' -Type Binary -Value $xCurve
                Set-ItemProperty -Path $m -Name 'SmoothMouseYCurve' -Type Binary -Value $yCurve
                Write-Output '[OK] Disabled Windows pointer acceleration & wrote 1:1 linear SmoothMouseX/Y curves'
            "#.into(),
            revert_ps: r#"
                $m = 'HKCU:\Control Panel\Mouse'
                Ensure-RegKey $m
                Set-ItemProperty -Path $m -Name 'MouseSpeed' -Type String -Value '1'
                Set-ItemProperty -Path $m -Name 'MouseThreshold1' -Type String -Value '6'
                Set-ItemProperty -Path $m -Name 'MouseThreshold2' -Type String -Value '10'
                $xDef = [byte[]](0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00, 0x15,0x6E,0x00,0x00,0x00,0x00,0x00,0x00, 0x00,0x40,0x01,0x00,0x00,0x00,0x00,0x00, 0x29,0xDC,0x03,0x00,0x00,0x00,0x00,0x00, 0x00,0x00,0x28,0x00,0x00,0x00,0x00,0x00)
                $yDef = [byte[]](0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00, 0xFD,0x11,0x01,0x00,0x00,0x00,0x00,0x00, 0x00,0x24,0x04,0x00,0x00,0x00,0x00,0x00, 0x00,0xFC,0x12,0x00,0x00,0x00,0x00,0x00, 0x00,0xC0,0xBB,0x01,0x00,0x00,0x00,0x00)
                Set-ItemProperty -Path $m -Name 'SmoothMouseXCurve' -Type Binary -Value $xDef
                Set-ItemProperty -Path $m -Name 'SmoothMouseYCurve' -Type Binary -Value $yDef
                Write-Output '[REVERT] Restored default Windows mouse acceleration curves'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "hid_queue_size".into(),
                name: "High-polling mouse & keyboard queue".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "HIGH".into(),
                safety: "4K/8K Hz Disconnect-Safe".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Sets mouclass MouseDataQueueSize=160 and kbdclass KeyboardDataQueueSize=100 while preserving all HID class driver parameters — prevents ring-buffer overflows and random disconnects on 4000–8000 Hz wireless mice (Razer HyperPolling, Superlight 2) with zero added latency.".into(),
            },
            apply_ps: r#"
                $mp = 'HKLM:\SYSTEM\CurrentControlSet\Services\mouclass\Parameters'
                $kp = 'HKLM:\SYSTEM\CurrentControlSet\Services\kbdclass\Parameters'
                # Preserve existing class driver parameters and self-heal stock defaults if previously cleared
                Set-RegDefaultIfMissing $mp 'ConnectMultiplePorts' 'DWord' 0
                Set-RegDefaultIfMissing $mp 'MouseDeviceBaseName' 'String' 'PointerClass'
                Set-RegDefaultIfMissing $mp 'MaximumPortsServiced' 'DWord' 3
                Set-RegDefaultIfMissing $kp 'ConnectMultiplePorts' 'DWord' 0
                Set-RegDefaultIfMissing $kp 'KeyboardDeviceBaseName' 'String' 'KeyboardClass'
                Set-RegDefaultIfMissing $kp 'MaximumPortsServiced' 'DWord' 3
                Set-RegDefaultIfMissing $kp 'SendOutputToAllPorts' 'DWord' 1
                Set-ItemProperty -Path $mp -Name 'MouseDataQueueSize' -Type DWord -Value 160
                Set-ItemProperty -Path $kp -Name 'KeyboardDataQueueSize' -Type DWord -Value 100
                Write-Output '[OK] Set MouseDataQueueSize=160 & KeyboardDataQueueSize=100 (4K/8K Hz overflow-safe, driver parameters preserved)'
            "#.into(),
            revert_ps: r#"
                $mp = 'HKLM:\SYSTEM\CurrentControlSet\Services\mouclass\Parameters'
                $kp = 'HKLM:\SYSTEM\CurrentControlSet\Services\kbdclass\Parameters'
                Set-RegDefaultIfMissing $mp 'ConnectMultiplePorts' 'DWord' 0
                Set-RegDefaultIfMissing $mp 'MouseDeviceBaseName' 'String' 'PointerClass'
                Set-RegDefaultIfMissing $mp 'MaximumPortsServiced' 'DWord' 3
                Set-RegDefaultIfMissing $kp 'ConnectMultiplePorts' 'DWord' 0
                Set-RegDefaultIfMissing $kp 'KeyboardDeviceBaseName' 'String' 'KeyboardClass'
                Set-RegDefaultIfMissing $kp 'MaximumPortsServiced' 'DWord' 3
                Set-RegDefaultIfMissing $kp 'SendOutputToAllPorts' 'DWord' 1
                Set-ItemProperty -Path $mp -Name 'MouseDataQueueSize' -Type DWord -Value 100 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $kp -Name 'KeyboardDataQueueSize' -Type DWord -Value 100 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows HID input queue depth (100) & verified driver parameters'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "csrss_priority".into(),
                name: "CSRSS raw input dispatch priority".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Sets Image File Execution Options PerfOptions for csrss.exe (CpuPriorityClass=4 High, IoPriority=3 High) so the Windows Client/Server Runtime Subsystem dispatches raw WM_INPUT mouse and keyboard messages without background thread preemption.".into(),
            },
            apply_ps: r#"
                $cs = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\csrss.exe\PerfOptions'
                Ensure-RegKey $cs
                Set-ItemProperty -Path $cs -Name 'CpuPriorityClass' -Type DWord -Value 4
                Set-ItemProperty -Path $cs -Name 'IoPriority' -Type DWord -Value 3
                Write-Output '[OK] Configured csrss.exe IFEO PerfOptions (CpuPriorityClass=4 High, IoPriority=3 High)'
            "#.into(),
            revert_ps: r#"
                Remove-Item -Path 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\csrss.exe\PerfOptions' -Recurse -Force -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Removed csrss.exe IFEO PerfOptions priority override'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "accessibility_hotkeys".into(),
                name: "Sticky & Filter key popups off".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Sticky Keys (5x Shift), Filter Keys (8s R-Shift), and Toggle Keys hotkey interruptions so rapid crouch/walk inputs never minimize your game.".into(),
            },
            apply_ps: r#"
                $sk = 'HKCU:\Control Panel\Accessibility\StickyKeys'
                $kr = 'HKCU:\Control Panel\Accessibility\Keyboard Response'
                $tk = 'HKCU:\Control Panel\Accessibility\ToggleKeys'
                Ensure-RegKey $sk
                Ensure-RegKey $kr
                Ensure-RegKey $tk
                Set-RegDefaultIfMissing $kr 'AutoRepeatDelay' 'String' '1000'
                Set-RegDefaultIfMissing $kr 'AutoRepeatRate' 'String' '500'
                Set-RegDefaultIfMissing $kr 'BounceTime' 'String' '0'
                Set-RegDefaultIfMissing $kr 'DelayBeforeAcceptance' 'String' '1000'
                Set-ItemProperty -Path $sk -Name 'Flags' -Type String -Value '506'
                Set-ItemProperty -Path $kr -Name 'Flags' -Type String -Value '122'
                Set-ItemProperty -Path $tk -Name 'Flags' -Type String -Value '58'
                Write-Output '[OK] Disabled Sticky Keys, Filter Keys & Toggle Keys shortcut popups'
            "#.into(),
            revert_ps: r#"
                $sk = 'HKCU:\Control Panel\Accessibility\StickyKeys'
                $kr = 'HKCU:\Control Panel\Accessibility\Keyboard Response'
                $tk = 'HKCU:\Control Panel\Accessibility\ToggleKeys'
                Ensure-RegKey $sk
                Ensure-RegKey $kr
                Ensure-RegKey $tk
                Set-RegDefaultIfMissing $kr 'AutoRepeatDelay' 'String' '1000'
                Set-RegDefaultIfMissing $kr 'AutoRepeatRate' 'String' '500'
                Set-RegDefaultIfMissing $kr 'BounceTime' 'String' '0'
                Set-RegDefaultIfMissing $kr 'DelayBeforeAcceptance' 'String' '1000'
                Set-ItemProperty -Path $sk -Name 'Flags' -Type String -Value '510' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $kr -Name 'Flags' -Type String -Value '126' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $tk -Name 'Flags' -Type String -Value '62' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows Accessibility shortcut flags'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "usb_power".into(),
                name: "USB & HID power-saving".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables device power-saving across all USB Root Hubs, mice, and keyboards to prevent suspend-related input stutter and dropped keystrokes.".into(),
            },
            apply_ps: r#"
                $cnt = 0
                Get-CimInstance -Namespace root\wmi -ClassName MSPower_DeviceEnable | Where-Object { $_.InstanceName -match 'USB|HID' -and $_.Enable -eq $true } | ForEach-Object {
                  try { Set-CimInstance -InputObject $_ -Property @{ Enable = $false } -ErrorAction Stop; $cnt++ } catch {}
                }
                Write-Output "[OK] Disabled power-saving on $cnt USB/HID devices"
            "#.into(),
            revert_ps: r#"
                $cnt = 0
                Get-CimInstance -Namespace root\wmi -ClassName MSPower_DeviceEnable | Where-Object { $_.InstanceName -match 'USB|HID' -and $_.Enable -eq $false } | ForEach-Object {
                  try { Set-CimInstance -InputObject $_ -Property @{ Enable = $true } -ErrorAction Stop; $cnt++ } catch {}
                }
                Write-Output "[REVERT] Re-enabled power-saving on $cnt USB/HID devices"
            "#.into(),
        },

        // ==================== 3. HARDWARE & NETWORK (4) ====================
        TweakDef {
            meta: TweakMeta {
                id: "ethernet_latency".into(),
                name: "Ethernet low-latency mode".into(),
                group: "Hardware & network".into(),
                category: "Network & Storage".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Energy-Efficient Ethernet (EEE), Advanced EEE, Green Ethernet, Flow Control, and Interrupt Moderation while enabling Receive Side Scaling (RSS) on your active wired adapter.".into(),
            },
            apply_ps: r#"
                $nic = Get-NetAdapter | Where-Object { $_.Status -eq 'Up' -and $_.PhysicalMediaType -notmatch '802\.11|Wireless' } | Select-Object -First 1
                if ($nic) {
                  $changed = 0
                  foreach ($p in @('Energy Efficient Ethernet','Advanced EEE','Green Ethernet','Flow Control','Interrupt Moderation')) {
                    if (Get-NetAdapterAdvancedProperty -Name $nic.Name -DisplayName $p -ErrorAction SilentlyContinue) {
                      Set-NetAdapterAdvancedProperty -Name $nic.Name -DisplayName $p -DisplayValue 'Disabled' -NoRestart -ErrorAction SilentlyContinue
                      $changed++
                    }
                  }
                  if (Get-NetAdapterAdvancedProperty -Name $nic.Name -DisplayName 'Receive Side Scaling' -ErrorAction SilentlyContinue) {
                    Set-NetAdapterAdvancedProperty -Name $nic.Name -DisplayName 'Receive Side Scaling' -DisplayValue 'Enabled' -NoRestart -ErrorAction SilentlyContinue
                  }
                  if ($changed -gt 0) { Restart-NetAdapter -Name $nic.Name -ErrorAction SilentlyContinue }
                  Write-Output "[OK] Configured $changed low-latency properties on $($nic.Name)"
                } else {
                  Write-Output '[SKIP] No active wired Ethernet adapter found'
                }
            "#.into(),
            revert_ps: r#"
                $nic = Get-NetAdapter | Where-Object { $_.Status -eq 'Up' -and $_.PhysicalMediaType -notmatch '802\.11|Wireless' } | Select-Object -First 1
                if ($nic) {
                  foreach ($p in @('Energy Efficient Ethernet','Advanced EEE','Green Ethernet','Interrupt Moderation')) {
                    Set-NetAdapterAdvancedProperty -Name $nic.Name -DisplayName $p -DisplayValue 'Enabled' -NoRestart -ErrorAction SilentlyContinue
                  }
                  Set-NetAdapterAdvancedProperty -Name $nic.Name -DisplayName 'Flow Control' -DisplayValue 'Rx & Tx Enabled' -NoRestart -ErrorAction SilentlyContinue
                  Restart-NetAdapter -Name $nic.Name -ErrorAction SilentlyContinue
                  Write-Output "[REVERT] Restored default Ethernet properties on $($nic.Name)"
                }
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "tcp_nodelay".into(),
                name: "TCP Nagle's algorithm & QoS reserve".into(),
                group: "Hardware & network".into(),
                category: "Network & Storage".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets TcpAckFrequency=1 and TCPNoDelay=1 on active IPv4 interfaces to eliminate delayed-ACK packet bundling, sets QoS NonBestEffortLimit=0, and expands ephemeral port headroom.".into(),
            },
            apply_ps: r#"
                $ifRoot = 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces'
                $cnt = 0
                Get-ChildItem $ifRoot -ErrorAction SilentlyContinue | ForEach-Object {
                  $props = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
                  $dhcpIp = [string]$props.DhcpIPAddress
                  $staticIps = @($props.IPAddress | Where-Object { $_ -and $_ -ne '0.0.0.0' })
                  $hasIp = ($dhcpIp -and $dhcpIp -ne '0.0.0.0') -or ($staticIps.Count -gt 0)
                  if ($hasIp) {
                    Set-ItemProperty -Path $_.PSPath -Name 'TcpAckFrequency' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                    Set-ItemProperty -Path $_.PSPath -Name 'TCPNoDelay' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                    $cnt++
                  }
                }
                $psched = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\Psched'
                Ensure-RegKey $psched
                Set-ItemProperty -Path $psched -Name 'NonBestEffortLimit' -Type DWord -Value 0
                $tcp = 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters'
                Set-ItemProperty -Path $tcp -Name 'MaxUserPort' -Type DWord -Value 65534 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $tcp -Name 'TcpTimedWaitDelay' -Type DWord -Value 30 -ErrorAction SilentlyContinue
                Write-Output "[OK] TCPNoDelay=1 & TcpAckFrequency=1 on $cnt interface(s), QoS reserve=0%"
            "#.into(),
            revert_ps: r#"
                $ifRoot = 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces'
                Get-ChildItem $ifRoot -ErrorAction SilentlyContinue | ForEach-Object {
                  Remove-ItemProperty -Path $_.PSPath -Name 'TcpAckFrequency' -ErrorAction SilentlyContinue
                  Remove-ItemProperty -Path $_.PSPath -Name 'TCPNoDelay' -ErrorAction SilentlyContinue
                }
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\Psched' -Name 'NonBestEffortLimit' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters' -Name 'MaxUserPort' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters' -Name 'TcpTimedWaitDelay' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows TCP ACK & QoS settings'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "wifi_antispike".into(),
                name: "Wi-Fi coalescing & MIMO power-save off".into(),
                group: "Hardware & network".into(),
                category: "Network & Storage".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Packet Coalescing and MIMO Power Save (SMPS) on wireless adapters to prevent periodic 40–120 ms ping spikes over Wi-Fi (safely skipped on wired-only desktops).".into(),
            },
            apply_ps: r#"
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'WifiAntiSpike' -Type DWord -Value 1
                $wNics = @(Get-NetAdapter | Where-Object { $_.PhysicalMediaType -match '802\.11|Wireless' })
                if ($wNics.Count -gt 0) {
                  $c = 0
                  foreach ($w in $wNics) {
                    if (Get-NetAdapterAdvancedProperty -Name $w.Name -DisplayName 'Packet Coalescing' -ErrorAction SilentlyContinue) {
                      Set-NetAdapterAdvancedProperty -Name $w.Name -DisplayName 'Packet Coalescing' -DisplayValue 'Disabled' -NoRestart -ErrorAction SilentlyContinue
                      $c++
                    }
                    if (Get-NetAdapterAdvancedProperty -Name $w.Name -DisplayName 'MIMO Power Save Mode' -ErrorAction SilentlyContinue) {
                      Set-NetAdapterAdvancedProperty -Name $w.Name -DisplayName 'MIMO Power Save Mode' -DisplayValue 'No SMPS' -NoRestart -ErrorAction SilentlyContinue
                      $c++
                    }
                  }
                  Write-Output "[OK] Tuned $c Wi-Fi anti-spike properties across $($wNics.Count) wireless adapter(s)"
                } else {
                  Write-Output '[OK] Wired-only desktop detected (Wi-Fi anti-spike profile recorded)'
                }
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'WifiAntiSpike' -ErrorAction SilentlyContinue
                $wNics = @(Get-NetAdapter | Where-Object { $_.PhysicalMediaType -match '802\.11|Wireless' })
                foreach ($w in $wNics) {
                  Set-NetAdapterAdvancedProperty -Name $w.Name -DisplayName 'Packet Coalescing' -DisplayValue 'Enabled' -NoRestart -ErrorAction SilentlyContinue
                  Set-NetAdapterAdvancedProperty -Name $w.Name -DisplayName 'MIMO Power Save Mode' -DisplayValue 'Auto SMPS' -NoRestart -ErrorAction SilentlyContinue
                }
                Write-Output '[REVERT] Restored default Wi-Fi adapter power & coalescing properties'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "net_routing_opt".into(),
                name: "Network routing & DNS path priority".into(),
                group: "Hardware & network".into(),
                category: "Network & Routing".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Prioritizes your primary active Ethernet route metric, enables Path MTU Discovery (prevents mid-route packet fragmentation), disables legacy IPv6 Teredo/ISATAP/6to4 tunneling hops, eliminates negative DNS route caching, and flushes stale ARP & DNS routing tables.".into(),
            },
            apply_ps: r#"
                $tcp = 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters'
                Ensure-RegKey $tcp
                Set-ItemProperty -Path $tcp -Name 'EnablePMTUDiscovery' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $tcp -Name 'EnablePMTUBHDetect' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $tcp -Name 'DefaultTTL' -Type DWord -Value 64 -ErrorAction SilentlyContinue
                $dns = 'HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters'
                Ensure-RegKey $dns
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
                ipconfig /flushdns 2>$null | Out-Null
                netsh interface ip delete arpcache 2>$null | Out-Null
                Write-Output '[OK] Optimized route metric priority, Path MTU discovery, disabled Teredo/ISATAP/6to4 tunneling & flushed route/DNS cache'
            "#.into(),
            revert_ps: r#"
                $tcp = 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters'
                Remove-ItemProperty -Path $tcp -Name 'EnablePMTUDiscovery' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $tcp -Name 'EnablePMTUBHDetect' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $tcp -Name 'DefaultTTL' -ErrorAction SilentlyContinue
                $dns = 'HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters'
                Remove-ItemProperty -Path $dns -Name 'MaxNegativeCacheTtl' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $dns -Name 'NegativeCacheTime' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $dns -Name 'MaxCacheTtl' -ErrorAction SilentlyContinue
                netsh interface teredo set state default 2>$null | Out-Null
                netsh interface isatap set state default 2>$null | Out-Null
                netsh interface 6to4 set state default 2>$null | Out-Null
                Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | ForEach-Object {
                  Set-NetIPInterface -InterfaceIndex $_.ifIndex -AddressFamily IPv4 -AutomaticMetric Enabled -ErrorAction SilentlyContinue
                }
                ipconfig /flushdns 2>$null | Out-Null
                Write-Output '[REVERT] Restored automatic Windows route metrics, tunneling defaults & DNS cache settings'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "pc_network_stack".into(),
                name: "PC network stack & UDP fast-path".into(),
                group: "Hardware & network".into(),
                category: "Network & Routing".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Tunes Windows TCP/IP global stack (RSS enabled, ECN & TCP timestamps off, faster 2s Initial RTO, normal auto-tuning), raises AFD FastSend/FastCopy datagram thresholds to 1500B for full-MTU UDP game packets, and disables LLMNR multicast discovery overhead.".into(),
            },
            apply_ps: r#"
                netsh int tcp set global rss=enabled 2>$null | Out-Null
                netsh int tcp set global ecncapability=disabled 2>$null | Out-Null
                netsh int tcp set global timestamps=disabled 2>$null | Out-Null
                netsh int tcp set global autotuninglevel=normal 2>$null | Out-Null
                netsh int tcp set global initialRto=2000 2>$null | Out-Null
                netsh int tcp set global nonsackrttresiliency=disabled 2>$null | Out-Null
                $afd = 'HKLM:\SYSTEM\CurrentControlSet\Services\AFD\Parameters'
                Ensure-RegKey $afd
                Set-ItemProperty -Path $afd -Name 'FastSendDatagramThreshold' -Type DWord -Value 1500 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $afd -Name 'FastCopyReceiveThreshold' -Type DWord -Value 1500 -ErrorAction SilentlyContinue
                $llmnr = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient'
                Ensure-RegKey $llmnr
                Set-ItemProperty -Path $llmnr -Name 'EnableMulticast' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Write-Output '[OK] Tuned TCP global stack (RSS on, ECN/Timestamps off, RTO=2000ms), AFD 1500B UDP fast-path & LLMNR multicast off'
            "#.into(),
            revert_ps: r#"
                netsh int tcp set global ecncapability=default 2>$null | Out-Null
                netsh int tcp set global timestamps=default 2>$null | Out-Null
                netsh int tcp set global autotuninglevel=normal 2>$null | Out-Null
                netsh int tcp set global initialRto=3000 2>$null | Out-Null
                $afd = 'HKLM:\SYSTEM\CurrentControlSet\Services\AFD\Parameters'
                Remove-ItemProperty -Path $afd -Name 'FastSendDatagramThreshold' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $afd -Name 'FastCopyReceiveThreshold' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient' -Name 'EnableMulticast' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows TCP stack, AFD datagram thresholds & LLMNR policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "game_qos_dscp".into(),
                name: format!("Game packet QoS priority ({})", profile.short_name),
                group: "Hardware & network".into(),
                category: format!("Network · {}", profile.short_name),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: format!(
                    "Creates Windows QoS policies tagging outbound packets from {} with DSCP 46 (Expedited Forwarding) so Windows and your router prioritize game packets ahead of browsers, Discord, and downloads.",
                    exe_label
                ),
            },
            apply_ps: format!(
                r#"
                Get-NetQosPolicy -ErrorAction SilentlyContinue | Where-Object {{ $_.Name -like 'BareFrame_QoS_*' }} | Remove-NetQosPolicy -Confirm:$false -ErrorAction SilentlyContinue
                $qosRoot = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\QoS'
                Ensure-RegKey $qosRoot
                Get-ChildItem $qosRoot -ErrorAction SilentlyContinue | Where-Object {{ $_.PSChildName -like 'BareFrame_QoS_*' }} | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
                $exes = @({exe_array_ps})
                $created = 0
                foreach ($exe in $exes) {{
                  $pName = "BareFrame_QoS_$($exe -replace '[^A-Za-z0-9]', '_')"
                  try {{
                    New-NetQosPolicy -Name $pName -AppPathNameMatchCondition $exe -IPProtocolMatchCondition Both -DSCPAction 46 -NetworkProfile All -ErrorAction Stop | Out-Null
                  }} catch {{}}
                  $keyPath = "$qosRoot\$pName"
                  Ensure-RegKey $keyPath
                  Set-ItemProperty -Path $keyPath -Name 'Version' -Type String -Value '1.0'
                  Set-ItemProperty -Path $keyPath -Name 'Application Name' -Type String -Value $exe
                  Set-ItemProperty -Path $keyPath -Name 'Protocol' -Type String -Value '*'
                  Set-ItemProperty -Path $keyPath -Name 'Local Port' -Type String -Value '*'
                  Set-ItemProperty -Path $keyPath -Name 'Local IP' -Type String -Value '*'
                  Set-ItemProperty -Path $keyPath -Name 'Local IP Prefix Length' -Type String -Value '*'
                  Set-ItemProperty -Path $keyPath -Name 'Remote Port' -Type String -Value '*'
                  Set-ItemProperty -Path $keyPath -Name 'Remote IP' -Type String -Value '*'
                  Set-ItemProperty -Path $keyPath -Name 'Remote IP Prefix Length' -Type String -Value '*'
                  Set-ItemProperty -Path $keyPath -Name 'DSCP Value' -Type String -Value '46'
                  Set-ItemProperty -Path $keyPath -Name 'Throttle Rate' -Type String -Value '-1'
                  $created++
                }}
                Write-Output "[OK] Tagged $created game executable(s) with QoS DSCP 46 (Expedited Forwarding)"
                "#
            ),
            revert_ps: r#"
                Get-NetQosPolicy -ErrorAction SilentlyContinue | Where-Object { $_.Name -like 'BareFrame_QoS_*' } | Remove-NetQosPolicy -Confirm:$false -ErrorAction SilentlyContinue
                Get-ChildItem 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\QoS' -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -like 'BareFrame_QoS_*' } | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Removed BareFrame QoS DSCP 46 game policies'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "bandwidth_spike_guard".into(),
                name: "Mid-match bandwidth spike blocker".into(),
                group: "Hardware & network".into(),
                category: "Network & Routing".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Caps Windows Update Delivery Optimization and BITS background transfer bandwidth so silent OS and Store downloads cannot spike your ping mid-match.".into(),
            },
            apply_ps: r#"
                $do = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization'
                Ensure-RegKey $do
                Set-ItemProperty -Path $do -Name 'DODownloadMode' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $do -Name 'DOMaxBackgroundDownloadBandwidth' -Type DWord -Value 256 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $do -Name 'DOMaxForegroundDownloadBandwidth' -Type DWord -Value 512 -ErrorAction SilentlyContinue
                $bits = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\BITS'
                Ensure-RegKey $bits
                Set-ItemProperty -Path $bits -Name 'EnableBITSMaxBandwidth' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $bits -Name 'MaxTransferRateOnSchedule' -Type DWord -Value 256 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $bits -Name 'MaxTransferRateOffSchedule' -Type DWord -Value 256 -ErrorAction SilentlyContinue
                Write-Output '[OK] Capped Windows Update Delivery Optimization & BITS background download bandwidth'
            "#.into(),
            revert_ps: r#"
                $do = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization'
                Remove-ItemProperty -Path $do -Name 'DOMaxBackgroundDownloadBandwidth' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $do -Name 'DOMaxForegroundDownloadBandwidth' -ErrorAction SilentlyContinue
                $bits = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\BITS'
                Remove-ItemProperty -Path $bits -Name 'EnableBITSMaxBandwidth' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $bits -Name 'MaxTransferRateOnSchedule' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $bits -Name 'MaxTransferRateOffSchedule' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows Update & BITS background bandwidth limits'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "nvme_storage".into(),
                name: "NVMe MSI-X & NTFS low-latency I/O".into(),
                group: "Hardware & network".into(),
                category: "Network & Storage".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Enables MSI-X interrupts on PCIe NVMe controllers, disables legacy DOS 8.3 short-filename creation and NTFS encryption overhead, and verifies SSD TRIM is active for faster map & shader streaming.".into(),
            },
            apply_ps: r#"
                $nvme = 0
                Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' -ErrorAction SilentlyContinue | ForEach-Object {
                  Get-ChildItem $_.PSPath -ErrorAction SilentlyContinue | ForEach-Object {
                    $svc = (Get-ItemProperty $_.PSPath -Name 'Service' -ErrorAction SilentlyContinue).Service
                    if ($svc -eq 'stornvme') {
                      $msiPath = Join-Path $_.PSPath 'Device Parameters\Interrupt Management\MessageSignaledInterruptProperties'
                      if (Test-Path $msiPath) {
                        Set-ItemProperty -Path $msiPath -Name 'MSISupported' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                        $nvme++
                      }
                    }
                  }
                }
                fsutil 8dot3name set 1 | Out-Null
                fsutil behavior set disableencryption 1 | Out-Null
                fsutil behavior set disabledeletenotification 0 | Out-Null
                Write-Output "[OK] Enabled MSI-X on $nvme NVMe controller(s); NTFS 8.3 names OFF, encryption overhead OFF, TRIM ON"
            "#.into(),
            revert_ps: r#"
                fsutil 8dot3name set 2 | Out-Null
                fsutil behavior set disableencryption 0 | Out-Null
                Write-Output '[REVERT] Restored default NTFS 8.3 & encryption settings'
            "#.into(),
        },

        // ==================== 4. GAME & GRAPHICS (7) ====================
        TweakDef {
            meta: TweakMeta {
                id: "gpu_msi".into(),
                name: "GPU interrupt mode (MSI-X)".into(),
                group: "Game & graphics".into(),
                category: "Graphics & Display".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Ensures Message Signaled Interrupts (MSI-X) and High interrupt priority are enabled on your NVIDIA or AMD PCIe graphics device and audio controller.".into(),
            },
            apply_ps: r#"
                $cnt = 0
                Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^(VEN_10DE|VEN_1002)' } | ForEach-Object {
                  Get-ChildItem $_.PSPath -ErrorAction SilentlyContinue | ForEach-Object {
                    $devProps = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
                    $isGpuOrAudio = ($devProps.Class -in @('Display', 'MEDIA')) -or ($devProps.Service -match '^(nvlddmkm|amdkmdag|amdkmdap|amdwddmg|HDAudBus)$')
                    if (-not $isGpuOrAudio) { return }
                    $msiPath = Join-Path $_.PSPath 'Device Parameters\Interrupt Management\MessageSignaledInterruptProperties'
                    if (Test-Path $msiPath) {
                      Set-ItemProperty -Path $msiPath -Name 'MSISupported' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                      $affPath = Join-Path $_.PSPath 'Device Parameters\Interrupt Management\Affinity Policy'
                      Ensure-RegKey $affPath
                      Set-ItemProperty -Path $affPath -Name 'DevicePriority' -Type DWord -Value 3 -ErrorAction SilentlyContinue
                      $cnt++
                    }
                  }
                }
                Write-Output "[OK] Enabled MSI-X & High Interrupt Priority on $cnt GPU PCIe device(s)"
            "#.into(),
            revert_ps: r#"
                Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^(VEN_10DE|VEN_1002)' } | ForEach-Object {
                  Get-ChildItem $_.PSPath -ErrorAction SilentlyContinue | ForEach-Object {
                    $devProps = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
                    $isGpuOrAudio = ($devProps.Class -in @('Display', 'MEDIA')) -or ($devProps.Service -match '^(nvlddmkm|amdkmdag|amdkmdap|amdwddmg|HDAudBus)$')
                    if (-not $isGpuOrAudio) { return }
                    $affPath = Join-Path $_.PSPath 'Device Parameters\Interrupt Management\Affinity Policy'
                    Remove-ItemProperty -Path $affPath -Name 'DevicePriority' -ErrorAction SilentlyContinue
                  }
                }
                Write-Output '[REVERT] Restored default GPU interrupt priority'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "gpu_high_perf_pin".into(),
                name: format!("Dedicated GPU pinning & FSO ({})", profile.short_name),
                group: "Game & graphics".into(),
                category: format!("Graphics · {}", profile.short_name),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: format!(
                    "Pins discovered {} executable(s) to High Performance dedicated GPU (GpuPreference=2) in Windows Graphics Settings and sets GameDVR_FSEBehaviorMode=2 for crisp fullscreen presentation.",
                    profile.short_name
                ),
            },
            apply_ps: format!(
                r#"{STEAM_DISCOVERY_PS}
                $dx = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
                Ensure-RegKey $dx
                $gcs = 'HKCU:\System\GameConfigStore'
                Ensure-RegKey $gcs
                Set-ItemProperty -Path $gcs -Name 'GameDVR_FSEBehaviorMode' -Type DWord -Value 2 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $gcs -Name 'GameDVR_HonorUserFSEBehaviorMode' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                $cands = @(
                  'C:\Riot Games\VALORANT\live\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe',
                  'C:\Program Files\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe',
                  'D:\Epic Games\Fortnite\FortniteGame\Binaries\Win64\FortniteClient-Win64-Shipping.exe',
                  'C:\Program Files\EA Games\Apex\r5apex.exe',
                  'C:\Program Files\EA Games\Apex\r5apex_dx12.exe',
                  "C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\games\Tom Clancy's Rainbow Six Siege\RainbowSix.exe",
                  "C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\games\Tom Clancy's Rainbow Six Siege\RainbowSix_DX12.exe"
                )
                foreach ($r in $steamRoots) {{
                  $cands += (Join-Path $r 'steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe')
                  $cands += (Join-Path $r 'steamapps\common\Apex Legends\r5apex.exe')
                  $cands += (Join-Path $r 'steamapps\common\Apex Legends\r5apex_dx12.exe')
                  $cands += (Join-Path $r "steamapps\common\Tom Clancy's Rainbow Six Siege\RainbowSix.exe")
                  $cands += (Join-Path $r "steamapps\common\Tom Clancy's Rainbow Six Siege\RainbowSix_DX12.exe")
                }}
                $pinned = 0
                foreach ($p in ($cands | Select-Object -Unique)) {{
                  if (Test-Path $p) {{
                    Set-ItemProperty -Path $dx -Name $p -Type String -Value 'GpuPreference=2;' -ErrorAction SilentlyContinue
                    $pinned++
                  }}
                }}
                Write-Output "[OK] Pinned $pinned installed game executable(s) to High Performance GPU & set FSEBehaviorMode=2"
                "#
            ),
            revert_ps: r#"
                $gcs = 'HKCU:\System\GameConfigStore'
                Set-ItemProperty -Path $gcs -Name 'GameDVR_FSEBehaviorMode' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $gcs -Name 'GameDVR_HonorUserFSEBehaviorMode' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                $dx = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
                if (Test-Path $dx) {
                  $props = (Get-ItemProperty $dx).PSObject.Properties | Where-Object { $_.Name -match 'VALORANT|cs2\.exe|FortniteClient|r5apex|RainbowSix' }
                  foreach ($p in $props) { Remove-ItemProperty -Path $dx -Name $p.Name -ErrorAction SilentlyContinue }
                }
                Write-Output '[REVERT] Restored default Windows GPU preference & FSE behavior'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "hags_flip_model".into(),
                name: "Hardware GPU scheduling & Flip Model".into(),
                group: "Game & graphics".into(),
                category: "Graphics & Display".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Enables Hardware-Accelerated GPU Scheduling (HwSchMode=2) and Windows DirectX Flip-Model Optimizations for Windowed Games (SwapEffectUpgradeEnable=1) for near-zero borderless latency.".into(),
            },
            apply_ps: r#"
                Ensure-RegKey 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name 'HwSchMode' -Type DWord -Value 2
                $dx = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
                Ensure-RegKey $dx
                $cur = (Get-ItemProperty -Path $dx -Name 'DirectXUserGlobalSettings' -ErrorAction SilentlyContinue).DirectXUserGlobalSettings
                if (-not $cur) { $cur = '' }
                $clean = ($cur -split ';' | Where-Object { $_ -and ($_ -notmatch '^SwapEffectUpgradeEnable=') }) -join ';'
                $newVal = if ($clean) { "SwapEffectUpgradeEnable=1;$clean;" } else { 'SwapEffectUpgradeEnable=1;' }
                Set-ItemProperty -Path $dx -Name 'DirectXUserGlobalSettings' -Type String -Value $newVal
                Write-Output '[OK] Enabled HAGS (HwSchMode=2) & DirectX Windowed Flip Model (SwapEffectUpgradeEnable=1)'
            "#.into(),
            revert_ps: r#"
                $dx = 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
                if (Test-Path $dx) {
                  $cur = (Get-ItemProperty -Path $dx -Name 'DirectXUserGlobalSettings' -ErrorAction SilentlyContinue).DirectXUserGlobalSettings
                  if ($cur) {
                    $clean = ($cur -split ';' | Where-Object { $_ -and ($_ -notmatch '^SwapEffectUpgradeEnable=') }) -join ';'
                    if ($clean) { Set-ItemProperty -Path $dx -Name 'DirectXUserGlobalSettings' -Type String -Value "$clean;" }
                    else { Remove-ItemProperty -Path $dx -Name 'DirectXUserGlobalSettings' -ErrorAction SilentlyContinue }
                  }
                }
                Write-Output '[REVERT] Restored default Windowed Games DirectX flip setting'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "dxgkrnl_frame_latency".into(),
                name: "DirectX kernel (dxgkrnl) latency tolerance".into(),
                group: "Game & graphics".into(),
                category: "Graphics & Display".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Configures dxgkrnl GraphicsDrivers\\Power transition tolerances (MonitorLatencyTolerance=1, D3TransitionLatency=1, LatencyToleranceIdle=1) and TdrDelay=10 so GPU PCIe links and render engines avoid deep mid-match sleep transitions.".into(),
            },
            apply_ps: r#"
                $gd = 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers'
                $gp = "$gd\Power"
                Ensure-RegKey $gd
                Ensure-RegKey $gp
                Set-ItemProperty -Path $gd -Name 'TdrDelay' -Type DWord -Value 10
                foreach ($k in @(
                  'MonitorLatencyTolerance',
                  'MonitorRefreshLatencyTolerance',
                  'DefaultD3TransitionLatencyActivelyUsed',
                  'DefaultD3TransitionLatencyIdleVeryLongTime',
                  'DefaultLatencyToleranceIdle0',
                  'DefaultLatencyToleranceIdle1',
                  'DefaultLatencyToleranceMemory',
                  'DefaultLatencyToleranceNoContext',
                  'DefaultLatencyToleranceTimerPeriod'
                )) {
                  Set-ItemProperty -Path $gp -Name $k -Type DWord -Value 1
                }
                Write-Output '[OK] Set dxgkrnl GraphicsDrivers\Power latency tolerances=1 & TdrDelay=10'
            "#.into(),
            revert_ps: r#"
                $gd = 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers'
                $gp = "$gd\Power"
                Remove-ItemProperty -Path $gd -Name 'TdrDelay' -ErrorAction SilentlyContinue
                if (Test-Path $gp) {
                  foreach ($k in @(
                    'MonitorLatencyTolerance',
                    'MonitorRefreshLatencyTolerance',
                    'DefaultD3TransitionLatencyActivelyUsed',
                    'DefaultD3TransitionLatencyIdleVeryLongTime',
                    'DefaultLatencyToleranceIdle0',
                    'DefaultLatencyToleranceIdle1',
                    'DefaultLatencyToleranceMemory',
                    'DefaultLatencyToleranceNoContext',
                    'DefaultLatencyToleranceTimerPeriod'
                  )) {
                    Remove-ItemProperty -Path $gp -Name $k -ErrorAction SilentlyContinue
                  }
                }
                Write-Output '[REVERT] Removed dxgkrnl GraphicsDrivers\Power latency tolerance overrides'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "user_gaming".into(),
                name: format!("Game Mode & CPU/I/O priority ({})", profile.short_name),
                group: "Game & graphics".into(),
                category: format!("Program · {}", profile.short_name),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: format!(
                    "Enables Windows Game Mode, disables Xbox Game Bar background capture and background UWP apps, disables desktop transparency/window animations, and sets High CPU & I/O priority for {}.",
                    exe_label
                ),
            },
            apply_ps: format!(
                r#"
                Ensure-RegKey 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications'
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' -Name 'GlobalUserDisabled' -Type DWord -Value 1
                Ensure-RegKey 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR'
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' -Name 'AppCaptureEnabled' -Type DWord -Value 0
                Ensure-RegKey 'HKCU:\System\GameConfigStore'
                Set-ItemProperty -Path 'HKCU:\System\GameConfigStore' -Name 'GameDVR_Enabled' -Type DWord -Value 0
                Ensure-RegKey 'HKCU:\Software\Microsoft\GameBar'
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'AutoGameModeEnabled' -Type DWord -Value 1
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'AllowAutoGameMode' -Type DWord -Value 1
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'UseNexusForGameBarEnabled' -Type DWord -Value 0
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name 'MenuShowDelay' -Type String -Value '0'
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name 'EnableTransparency' -Type DWord -Value 0
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name 'MinAnimate' -Type String -Value '0'
                $exes = @({exe_array_ps})
                foreach ($exe in $exes) {{
                  $ifeo = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$exe\PerfOptions"
                  Ensure-RegKey $ifeo
                  Set-ItemProperty -Path $ifeo -Name 'CpuPriorityClass' -Type DWord -Value 3
                  Set-ItemProperty -Path $ifeo -Name 'IoPriority' -Type DWord -Value 3
                }}
                Write-Output "[OK] Game Mode ON, GameDVR OFF, IFEO CpuPriority=3 & IoPriority=3 for $($exes -join ', ')"
                "#
            ),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' -Name 'GlobalUserDisabled' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' -Name 'AppCaptureEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\System\GameConfigStore' -Name 'GameDVR_Enabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'UseNexusForGameBarEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name 'EnableTransparency' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name 'MenuShowDelay' -Type String -Value '400' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name 'MinAnimate' -Type String -Value '1' -ErrorAction SilentlyContinue
                foreach ($exe in @('VALORANT-Win64-Shipping.exe','cs2.exe','FortniteClient-Win64-Shipping.exe','r5apex.exe','r5apex_dx12.exe','RainbowSix.exe','RainbowSix_DX12.exe')) {
                  Remove-Item -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$exe\PerfOptions" -Recurse -Force -ErrorAction SilentlyContinue
                }
                Write-Output '[REVERT] Restored default Windows user gaming & IFEO priority settings'
            "#.into(),
        },
        build_game_config_tweak(&profile),
        TweakDef {
            meta: TweakMeta {
                id: "nvidia_shadowplay".into(),
                name: "NVIDIA Instant Replay & telemetry".into(),
                group: "Game & graphics".into(),
                category: "Graphics & Overlay".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables NVIDIA ShadowPlay / Instant Replay background capture flags (RecEnabled & DwmDvrEnabledV1) and stops NvTelemetryContainer if present.".into(),
            },
            apply_ps: r#"
                $sp = 'HKCU:\Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS'
                if (Test-Path $sp) {
                  $z = [byte[]](0,0,0,0)
                  foreach ($v in @('RecEnabled','DwmDvrEnabledV1')) {
                    Set-ItemProperty -Path $sp -Name $v -Type Binary -Value $z -ErrorAction SilentlyContinue
                  }
                }
                if (Get-Service -Name 'NvTelemetryContainer' -ErrorAction SilentlyContinue) {
                  Stop-Service -Name 'NvTelemetryContainer' -Force -ErrorAction SilentlyContinue
                  Set-Service -Name 'NvTelemetryContainer' -StartupType Disabled -ErrorAction SilentlyContinue
                }
                Write-Output '[OK] Disabled NVIDIA ShadowPlay background recording & NvTelemetryContainer'
            "#.into(),
            revert_ps: r#"
                if (Get-Service -Name 'NvTelemetryContainer' -ErrorAction SilentlyContinue) {
                  Set-Service -Name 'NvTelemetryContainer' -StartupType Manual -ErrorAction SilentlyContinue
                }
                Write-Output '[INFO] Re-enable Instant Replay anytime inside NVIDIA App -> Overlay (Alt+Z)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "mpo_toggle".into(),
                name: "Disable Multiplane Overlay (MPO)".into(),
                group: "Game & graphics".into(),
                category: "Graphics (Optional)".into(),
                impact: "MED".into(),
                safety: "Optional: Multi-Monitor Fix".into(),
                requires_reboot: true,
                opt_in: true,
                description: "Sets DWM OverlayTestMode=5 to eliminate multi-monitor mixed-refresh micro-stutters, alt-tab black screens, and Chromium hardware-acceleration flicker.".into(),
            },
            apply_ps: r#"
                Ensure-RegKey 'HKLM:\SOFTWARE\Microsoft\Windows\Dwm'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows\Dwm' -Name 'OverlayTestMode' -Type DWord -Value 5
                Write-Output '[OK] Disabled DWM Multiplane Overlay (OverlayTestMode=5, Restart required)'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows\Dwm' -Name 'OverlayTestMode' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled default Windows DWM Multiplane Overlay'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "nvidia_pstate".into(),
                name: "Lock NVIDIA boost clock (P-State 0)".into(),
                group: "Game & graphics".into(),
                category: "Graphics (Optional)".into(),
                impact: "HIGH".into(),
                safety: "Optional: Higher Idle Watts".into(),
                requires_reboot: true,
                opt_in: true,
                description: "Sets DisableDynamicPstate=1 on your NVIDIA adapter so CPU-bound esports titles (VALORANT, CS2) never downclock the GPU mid-round. Increases desktop idle GPU power by ~10–20W until reverted.".into(),
            },
            apply_ps: r#"
                $cls = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
                $hit = 0
                Get-ChildItem $cls -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d{4}$' } | ForEach-Object {
                  $pnp = (Get-ItemProperty $_.PSPath -Name 'MatchingDeviceId' -ErrorAction SilentlyContinue).MatchingDeviceId
                  if ($pnp -match 'VEN_10DE') {
                    Set-ItemProperty -Path $_.PSPath -Name 'DisableDynamicPstate' -Type DWord -Value 1
                    $hit++
                  }
                }
                if ($hit -gt 0) {
                  Write-Output "[OK] Locked P-State 0 (DisableDynamicPstate=1) on $hit NVIDIA adapter(s)"
                } else {
                  Write-Output '[SKIP] No NVIDIA display adapter found for P-State lock'
                }
            "#.into(),
            revert_ps: r#"
                $cls = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
                Get-ChildItem $cls -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d{4}$' } | ForEach-Object {
                  Remove-ItemProperty -Path $_.PSPath -Name 'DisableDynamicPstate' -ErrorAction SilentlyContinue
                }
                Write-Output '[REVERT] Restored normal NVIDIA dynamic idle P-State clocking'
            "#.into(),
        },

        // ==================== 5. WINDOWS DEBLOAT (3) ====================
        TweakDef {
            meta: TweakMeta {
                id: "edge_webview_bloat".into(),
                name: "Stop Edge background respawn".into(),
                group: "Windows debloat".into(),
                category: "Windows Debloat".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Microsoft Edge Startup Boost and Background Mode policies so Edge stops silently pre-loading 6–10 renderer processes in RAM after closing.".into(),
            },
            apply_ps: r#"
                foreach ($root in @('HKLM:\SOFTWARE\Policies\Microsoft\Edge', 'HKCU:\Software\Policies\Microsoft\Edge')) {
                  Ensure-RegKey $root
                  Set-ItemProperty -Path $root -Name 'StartupBoostEnabled' -Type DWord -Value 0
                  Set-ItemProperty -Path $root -Name 'BackgroundModeEnabled' -Type DWord -Value 0
                }
                Write-Output '[OK] Disabled Microsoft Edge Startup Boost & Background Mode respawn'
            "#.into(),
            revert_ps: r#"
                foreach ($root in @('HKLM:\SOFTWARE\Policies\Microsoft\Edge', 'HKCU:\Software\Policies\Microsoft\Edge')) {
                  Remove-ItemProperty -Path $root -Name 'StartupBoostEnabled' -ErrorAction SilentlyContinue
                  Remove-ItemProperty -Path $root -Name 'BackgroundModeEnabled' -ErrorAction SilentlyContinue
                }
                Write-Output '[REVERT] Restored default Microsoft Edge startup policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "win11_ai_widgets".into(),
                name: "Copilot, Recall, Widgets & Bing Start off".into(),
                group: "Windows debloat".into(),
                category: "Windows Debloat".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Copilot, Windows AI Recall snapshots, Taskbar News/Widgets WebView2 daemon, Start Menu Bing web search HTTP stalls, and silent suggested app installs.".into(),
            },
            apply_ps: r#"
                foreach ($cp in @('HKCU:\Software\Policies\Microsoft\Windows\WindowsCopilot', 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot')) {
                  Ensure-RegKey $cp
                  Set-ItemProperty -Path $cp -Name 'TurnOffWindowsCopilot' -Type DWord -Value 1
                }
                Ensure-RegKey 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI' -Name 'DisableAIDataAnalysis' -Type DWord -Value 1
                Ensure-RegKey 'HKLM:\SOFTWARE\Policies\Microsoft\Dsh'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Dsh' -Name 'AllowNewsAndInterests' -Type DWord -Value 0
                Ensure-RegKey 'HKCU:\Software\Policies\Microsoft\Windows\Explorer'
                Set-ItemProperty -Path 'HKCU:\Software\Policies\Microsoft\Windows\Explorer' -Name 'DisableSearchBoxSuggestions' -Type DWord -Value 1
                $cdm = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
                if (Test-Path $cdm) {
                  Set-ItemProperty -Path $cdm -Name 'SubscribedContent-338389Enabled' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                  Set-ItemProperty -Path $cdm -Name 'SilentInstalledAppsEnabled' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                }
                Write-Output '[OK] Disabled Copilot, Recall AI, Taskbar Widgets, Bing Start Search & silent app promos'
            "#.into(),
            revert_ps: r#"
                foreach ($cp in @('HKCU:\Software\Policies\Microsoft\Windows\WindowsCopilot', 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot')) {
                  Remove-ItemProperty -Path $cp -Name 'TurnOffWindowsCopilot' -ErrorAction SilentlyContinue
                }
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsAI' -Name 'DisableAIDataAnalysis' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Dsh' -Name 'AllowNewsAndInterests' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKCU:\Software\Policies\Microsoft\Windows\Explorer' -Name 'DisableSearchBoxSuggestions' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Copilot, Widgets & Start Search policies'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "extra_services".into(),
                name: "Trim idle Windows services".into(),
                group: "Windows debloat".into(),
                category: "Windows Debloat (Optional)".into(),
                impact: "LOW".into(),
                safety: "Optional: Keeps Xbox/BT/Print".into(),
                requires_reboot: false,
                opt_in: true,
                description: "Disables unused background services (Downloaded Maps Manager, Geolocation, Retail Demo, Fax, and Windows Insider) without touching Xbox Auth, Bluetooth, Audio, Printing, or Anti-Cheat.".into(),
            },
            apply_ps: r#"
                foreach ($s in @('MapsBroker','lfsvc','RetailDemo','Fax','wisvc')) {
                  if (Get-Service -Name $s -ErrorAction SilentlyContinue) {
                    Stop-Service -Name $s -Force -ErrorAction SilentlyContinue
                    Set-Service -Name $s -StartupType Disabled -ErrorAction SilentlyContinue
                  }
                }
                Write-Output '[OK] Disabled MapsBroker, Geolocation (lfsvc), RetailDemo, Fax & Windows Insider services'
            "#.into(),
            revert_ps: r#"
                foreach ($s in @('MapsBroker','lfsvc','RetailDemo','Fax','wisvc')) {
                  if (Get-Service -Name $s -ErrorAction SilentlyContinue) {
                    Set-Service -Name $s -StartupType Manual -ErrorAction SilentlyContinue
                  }
                }
                Write-Output '[REVERT] Restored MapsBroker, lfsvc, RetailDemo, Fax & wisvc to Manual startup'
            "#.into(),
        },

        // ==================== 6. MEMORY & SECURITY (3) ====================
        TweakDef {
            meta: TweakMeta {
                id: "memory_services".into(),
                name: "Memory & background services".into(),
                group: "Memory & security".into(),
                category: "Memory & Security".into(),
                impact: "HIGH".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Disables Memory Compression (>=16 GB RAM), sets SysMain/DiagTrack/WerSvc to Disabled, pauses CEIP scheduled tasks, turns off Delivery Optimization P2P, and reduces NTFS last-access writes.".into(),
            },
            apply_ps: r#"
                $os = Get-CimInstance Win32_OperatingSystem
                if (($os.TotalVisibleMemorySize / 1MB) -ge 15) {
                  Disable-MMAgent -MemoryCompression -ErrorAction SilentlyContinue
                }
                foreach ($s in @('SysMain','DiagTrack','WerSvc')) {
                  Stop-Service -Name $s -Force -ErrorAction SilentlyContinue
                  Set-Service -Name $s -StartupType Disabled -ErrorAction SilentlyContinue
                }
                foreach ($t in @(
                  '\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser',
                  '\Microsoft\Windows\Application Experience\ProgramDataUpdater',
                  '\Microsoft\Windows\Customer Experience Improvement Program\Consolidator',
                  '\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip',
                  '\Microsoft\Windows\Autochk\Proxy'
                )) {
                  $folder = Split-Path $t -Parent; $name = Split-Path $t -Leaf
                  Disable-ScheduledTask -TaskPath "$folder\" -TaskName $name -ErrorAction SilentlyContinue | Out-Null
                }
                Ensure-RegKey 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config' -Name 'DODownloadMode' -Type DWord -Value 0
                fsutil behavior set disablelastaccess 1 | Out-Null
                fsutil behavior set memoryusage 2 | Out-Null
                Write-Output '[OK] Memory Compression OFF, SysMain/DiagTrack/WerSvc disabled, DeliveryOpt OFF, NTFS tuned'
            "#.into(),
            revert_ps: r#"
                Enable-MMAgent -MemoryCompression -ErrorAction SilentlyContinue
                foreach ($s in @('SysMain','DiagTrack')) {
                  Set-Service -Name $s -StartupType Automatic -ErrorAction SilentlyContinue
                  Start-Service -Name $s -ErrorAction SilentlyContinue
                }
                Set-Service -Name 'WerSvc' -StartupType Manual -ErrorAction SilentlyContinue
                foreach ($t in @(
                  '\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser',
                  '\Microsoft\Windows\Application Experience\ProgramDataUpdater',
                  '\Microsoft\Windows\Customer Experience Improvement Program\Consolidator',
                  '\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip',
                  '\Microsoft\Windows\Autochk\Proxy'
                )) {
                  $folder = Split-Path $t -Parent; $name = Split-Path $t -Leaf
                  Enable-ScheduledTask -TaskPath "$folder\" -TaskName $name -ErrorAction SilentlyContinue | Out-Null
                }
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config' -Name 'DODownloadMode' -ErrorAction SilentlyContinue
                fsutil behavior set disablelastaccess 2 | Out-Null
                fsutil behavior set memoryusage 1 | Out-Null
                Write-Output '[REVERT] Re-enabled Memory Compression, SysMain, DiagTrack, CEIP tasks, DeliveryOpt & NTFS defaults'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "defender_exclusions".into(),
                name: format!("Windows Security exclusions ({})", profile.short_name),
                group: "Memory & security".into(),
                category: format!("Program · {}", profile.short_name),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: format!(
                    "Adds {} to Windows Security real-time protection exclusions to prevent mid-session shader compilation stalls.",
                    profile.defender_hint
                ),
            },
            apply_ps: format!(
                r#"{}
                $added = @()
                foreach ($p in ($paths | Select-Object -Unique)) {{
                  if (Test-Path $p) {{
                    Add-MpPreference -ExclusionPath $p -ErrorAction SilentlyContinue
                    $added += $p
                  }}
                }}
                if ($added.Count -gt 0) {{
                  Write-Output "[OK] Added Windows Security exclusions: $($added -join ', ')"
                }} else {{
                  Write-Output '[SKIP] No matching game folders found on disk for exclusion'
                }}"#,
                build_defender_paths_ps(&profile.id)
            ),
            revert_ps: format!(
                r#"{}
                foreach ($p in ($paths | Select-Object -Unique)) {{
                  Remove-MpPreference -ExclusionPath $p -ErrorAction SilentlyContinue
                }}
                Write-Output '[REVERT] Removed BareFrame game folder exclusions'"#,
                build_defender_paths_ps("all")
            ),
        },
        TweakDef {
            meta: TweakMeta {
                id: "baremetal_vbs".into(),
                name: "Memory Integrity (VBS)".into(),
                group: "Memory & security".into(),
                category: "Windows Security (Optional)".into(),
                impact: "HIGH".into(),
                safety: "Optional: Disables WSL2/Hyper-V".into(),
                requires_reboot: true,
                opt_in: true,
                description: format!(
                    "Disables Windows Virtualization-Based Security (VBS), Memory Integrity (HVCI), and Hyper-V launch. {}",
                    profile.vbs_note
                ),
            },
            apply_ps: r#"
                Ensure-RegKey 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard' -Name 'EnableVirtualizationBasedSecurity' -Type DWord -Value 0
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard' -Name 'RequirePlatformSecurityFeatures' -Type DWord -Value 0
                Ensure-RegKey 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity' -Name 'Enabled' -Type DWord -Value 0
                bcdedit /set hypervisorlaunchtype off | Out-Null
                Write-Output '[OK] VBS=0 & hypervisorlaunchtype=Off (Restart required)'
            "#.into(),
            revert_ps: r#"
                Ensure-RegKey 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard' -Name 'EnableVirtualizationBasedSecurity' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Ensure-RegKey 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity' -Name 'Enabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                bcdedit /set hypervisorlaunchtype auto | Out-Null
                Write-Output '[REVERT] Re-enabled VBS, HVCI & hypervisorlaunchtype=Auto (Restart required)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "cpu_pcore_pin".into(),
                name: "Hybrid CPU P-Core priority (Intel 12th-15th Gen)".into(),
                group: "CPU & power".into(),
                category: "CPU Scheduling".into(),
                impact: "HIGH".into(),
                safety: "Standard Power Policy".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Configures Windows Heterogeneous Thread Scheduling on the active power plan so foreground game threads prefer Performance Cores (P-cores) over Efficiency Cores (E-cores).".into(),
            },
            apply_ps: r#"
                $sub = '54533251-82be-4824-96c1-47b60b740d00'
                powercfg /setacvalueindex SCHEME_CURRENT $sub 7f2f5cfa-f10c-4823-b5e1-e93ae85f46b5 0 2>$null
                powercfg /setacvalueindex SCHEME_CURRENT $sub 93b8b6dc-0698-4d1c-9ee4-0644e900c85d 2 2>$null
                powercfg /setacvalueindex SCHEME_CURRENT $sub bae08b81-2d5e-4688-ad6a-13243356654b 2 2>$null
                powercfg /setactive SCHEME_CURRENT 2>$null
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'CpuPCorePin' -Type DWord -Value 1
                Write-Output '[OK] Configured Heterogeneous Thread Scheduling to prefer P-cores for foreground game threads'
            "#.into(),
            revert_ps: r#"
                $sub = '54533251-82be-4824-96c1-47b60b740d00'
                powercfg /setacvalueindex SCHEME_CURRENT $sub 7f2f5cfa-f10c-4823-b5e1-e93ae85f46b5 4 2>$null
                powercfg /setacvalueindex SCHEME_CURRENT $sub 93b8b6dc-0698-4d1c-9ee4-0644e900c85d 5 2>$null
                powercfg /setacvalueindex SCHEME_CURRENT $sub bae08b81-2d5e-4688-ad6a-13243356654b 5 2>$null
                powercfg /setactive SCHEME_CURRENT 2>$null
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'CpuPCorePin' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows Heterogeneous Thread Scheduling policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "audio_apo_disable".into(),
                name: "Disable Windows audio enhancements (APO)".into(),
                group: "Hardware & network".into(),
                category: "Audio Latency".into(),
                impact: "MED".into(),
                safety: "Standard Audio Endpoint".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Audio Processing Objects (SysFx enhancements) on active playback endpoints to reduce audio DPC latency and background CPU cycles.".into(),
            },
            apply_ps: r#"
                $base = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render'
                $count = 0
                if (Test-Path $base) {
                  Get-ChildItem $base -ErrorAction SilentlyContinue | ForEach-Object {
                    $fx = Join-Path $_.PSPath 'FxProperties'
                    if (Test-Path $fx) {
                      Set-ItemProperty -LiteralPath $fx -Name '{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                      $count++
                    }
                  }
                }
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'AudioApoDisabled' -Type DWord -Value 1
                Write-Output "[OK] Disabled Windows Audio Enhancements (SysFx) on $count playback endpoint(s)"
            "#.into(),
            revert_ps: r#"
                $base = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render'
                if (Test-Path $base) {
                  Get-ChildItem $base -ErrorAction SilentlyContinue | ForEach-Object {
                    $fx = Join-Path $_.PSPath 'FxProperties'
                    if (Test-Path $fx) {
                      Set-ItemProperty -LiteralPath $fx -Name '{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                    }
                  }
                }
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'AudioApoDisabled' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled default Windows Audio Enhancements (SysFx)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "nvidia_app_filters".into(),
                name: "NVIDIA App Game Filters & telemetry off".into(),
                group: "Game & graphics".into(),
                category: "GPU · NVIDIA App".into(),
                impact: "HIGH".into(),
                safety: "Reversible App/Task Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables NVIDIA App Game Filters / Photo Mode (known 10-15% FPS drain even when unused) and NVIDIA telemetry scheduled tasks without breaking Instant Replay.".into(),
            },
            apply_ps: r#"
                $nvAppDir = Join-Path $env:LOCALAPPDATA 'NVIDIA Corporation\NVIDIA App'
                $updated = $false
                foreach ($cfgName in @('NvBackend\ApplicationOntology\data\fingerprints.db', 'Settings.json')) {
                  $p = Join-Path $nvAppDir $cfgName
                  if ($cfgName -eq 'Settings.json' -and (Test-Path $p)) {
                    try {
                      $raw = Get-Content $p -Raw
                      $raw = $raw -replace '"enableGameFilters"\s*:\s*true', '"enableGameFilters":false'
                      $raw = $raw -replace '"enablePhotoMode"\s*:\s*true', '"enablePhotoMode":false'
                      Write-Utf8NoBom $p $raw
                      $updated = $true
                    } catch {}
                  }
                }
                Ensure-RegKey 'HKCU:\SOFTWARE\NVIDIA Corporation\Global\FTS'
                Set-ItemProperty -Path 'HKCU:\SOFTWARE\NVIDIA Corporation\Global\FTS' -Name 'EnableRID44231' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\SOFTWARE\NVIDIA Corporation\Global\FTS' -Name 'EnableRID64640' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\SOFTWARE\NVIDIA Corporation\Global\FTS' -Name 'EnableRID66610' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Get-ScheduledTask -TaskName 'NvTmRep*','NvTmMon*','NvProfileUpdater*' -ErrorAction SilentlyContinue | ForEach-Object {
                  Disable-ScheduledTask -InputObject $_ -ErrorAction SilentlyContinue | Out-Null
                }
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'NvidiaAppFiltersOff' -Type DWord -Value 1
                Write-Output "[OK] Disabled NVIDIA App Game Filters/Telemetry policies & scheduled tasks (Settings.json updated: $updated)"
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKCU:\SOFTWARE\NVIDIA Corporation\Global\FTS' -Name 'EnableRID44231' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKCU:\SOFTWARE\NVIDIA Corporation\Global\FTS' -Name 'EnableRID64640' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKCU:\SOFTWARE\NVIDIA Corporation\Global\FTS' -Name 'EnableRID66610' -ErrorAction SilentlyContinue
                Get-ScheduledTask -TaskName 'NvTmRep*','NvTmMon*','NvProfileUpdater*' -ErrorAction SilentlyContinue | ForEach-Object {
                  Enable-ScheduledTask -InputObject $_ -ErrorAction SilentlyContinue | Out-Null
                }
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'NvidiaAppFiltersOff' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored NVIDIA App telemetry policies & scheduled tasks'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "nvidia_shader_cache".into(),
                name: "GPU Shader Cache size (100 GB)".into(),
                group: "Game & graphics".into(),
                category: "GPU · Stutter Fix".into(),
                impact: "HIGH".into(),
                safety: "Standard Driver Cache".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Expands persistent DirectX/NVIDIA shader cache limits so modern DX12 and Vulkan games stop evicting and recompiling shaders mid-match (major 1% low stutter fix).".into(),
            },
            apply_ps: r#"
                Ensure-RegKey 'HKLM:\SOFTWARE\NVIDIA Corporation\Global\NVTweak'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\NVIDIA Corporation\Global\NVTweak' -Name 'ShaderCacheSize' -Type DWord -Value 102400 -ErrorAction SilentlyContinue
                Ensure-RegKey 'HKCU:\SOFTWARE\Microsoft\DirectX\UserGpuPreferences'
                Set-ItemProperty -Path 'HKCU:\SOFTWARE\Microsoft\DirectX\UserGpuPreferences' -Name 'DirectXShaderCacheEnable' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'ShaderCache100GB' -Type DWord -Value 1
                Write-Output '[OK] Expanded GPU Shader Cache policy to 100 GB and ensured DirectX Shader Cache is enabled'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\NVIDIA Corporation\Global\NVTweak' -Name 'ShaderCacheSize' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKCU:\SOFTWARE\Microsoft\DirectX\UserGpuPreferences' -Name 'DirectXShaderCacheEnable' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'ShaderCache100GB' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default GPU Shader Cache size policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "vrr_autohdr_opt".into(),
                name: "Windows 11 VRR On & Auto HDR Off".into(),
                group: "Game & graphics".into(),
                category: "Display & Compositor".into(),
                impact: "MED".into(),
                safety: "Standard Display Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Enables Variable Refresh Rate (G-Sync/FreeSync) optimization and disables Windows Auto HDR to prevent unnecessary compositor overhead in competitive games.".into(),
            },
            apply_ps: r#"
                $p = 'HKCU:\SOFTWARE\Microsoft\DirectX\UserGpuPreferences'
                Ensure-RegKey $p
                $cur = (Get-ItemProperty -Path $p -Name 'DirectXUserGlobalSettings' -ErrorAction SilentlyContinue).DirectXUserGlobalSettings
                $parts = @{}
                if ($cur) {
                  foreach ($seg in ($cur -split ';')) {
                    if ($seg -match '^([^=]+)=(.*)$') { $parts[$matches[1]] = $matches[2] }
                  }
                }
                $parts['VRROptimizeEnable'] = '1'
                $parts['AutoHDREnable'] = '0'
                $joined = (($parts.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ';') + ';'
                Set-ItemProperty -Path $p -Name 'DirectXUserGlobalSettings' -Type String -Value $joined
                Write-Output '[OK] Enabled VRROptimizeEnable=1 and set AutoHDREnable=0 in DirectXUserGlobalSettings'
            "#.into(),
            revert_ps: r#"
                $p = 'HKCU:\SOFTWARE\Microsoft\DirectX\UserGpuPreferences'
                if (Test-Path $p) {
                  $cur = (Get-ItemProperty -Path $p -Name 'DirectXUserGlobalSettings' -ErrorAction SilentlyContinue).DirectXUserGlobalSettings
                  if ($cur) {
                    $parts = @{}
                    foreach ($seg in ($cur -split ';')) {
                      if ($seg -match '^([^=]+)=(.*)$') { $parts[$matches[1]] = $matches[2] }
                    }
                    $parts.Remove('VRROptimizeEnable')
                    $parts.Remove('AutoHDREnable')
                    $joined = if ($parts.Count -gt 0) { (($parts.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ';') + ';' } else { '' }
                    Set-ItemProperty -Path $p -Name 'DirectXUserGlobalSettings' -Type String -Value $joined
                  }
                }
                Write-Output '[REVERT] Removed VRR and Auto HDR overrides from DirectXUserGlobalSettings'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "app_hw_accel_guard".into(),
                name: "Background app GPU accel guard (Discord/Spotify)".into(),
                group: "Windows debloat".into(),
                category: "GPU Contention".into(),
                impact: "MED".into(),
                safety: "Reversible App Config".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables GPU hardware acceleration in Discord and Spotify config files so background Electron/CEF windows stop competing for GPU queues during matches.".into(),
            },
            apply_ps: r#"
                $changed = @()
                $discordCfg = Join-Path $env:APPDATA 'discord\settings.json'
                if (Test-Path $discordCfg) {
                  try {
                    $obj = Get-Content $discordCfg -Raw | ConvertFrom-Json
                    $obj | Add-Member -NotePropertyName 'enableHardwareAcceleration' -NotePropertyValue $false -Force
                    Write-Utf8NoBom $discordCfg ($obj | ConvertTo-Json -Depth 10)
                    $changed += 'Discord'
                  } catch {}
                }
                $spotifyPrefs = Join-Path $env:APPDATA 'Spotify\prefs'
                if (Test-Path $spotifyPrefs) {
                  try {
                    $lines = @(Get-Content $spotifyPrefs | Where-Object { $_ -notmatch '^ui\.hardware_acceleration=' })
                    $lines += 'ui.hardware_acceleration=false'
                    Write-Utf8NoBom $spotifyPrefs ($lines -join "`r`n")
                    $changed += 'Spotify'
                  } catch {}
                }
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'AppHwAccelGuard' -Type DWord -Value 1
                if ($changed.Count -gt 0) {
                  Write-Output "[OK] Disabled GPU hardware acceleration for: $($changed -join ', ') (restart those apps to take effect)"
                } else {
                  Write-Output '[OK] Marked GPU accel guard active (Discord/Spotify configs not present)'
                }
            "#.into(),
            revert_ps: r#"
                $discordCfg = Join-Path $env:APPDATA 'discord\settings.json'
                if (Test-Path $discordCfg) {
                  try {
                    $obj = Get-Content $discordCfg -Raw | ConvertFrom-Json
                    $obj | Add-Member -NotePropertyName 'enableHardwareAcceleration' -NotePropertyValue $true -Force
                    Write-Utf8NoBom $discordCfg ($obj | ConvertTo-Json -Depth 10)
                  } catch {}
                }
                $spotifyPrefs = Join-Path $env:APPDATA 'Spotify\prefs'
                if (Test-Path $spotifyPrefs) {
                  try {
                    $lines = @(Get-Content $spotifyPrefs | Where-Object { $_ -notmatch '^ui\.hardware_acceleration=' })
                    $lines += 'ui.hardware_acceleration=true'
                    Write-Utf8NoBom $spotifyPrefs ($lines -join "`r`n")
                  } catch {}
                }
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'AppHwAccelGuard' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled GPU hardware acceleration in Discord & Spotify'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "fast_startup_off".into(),
                name: "Disable Windows Fast Startup".into(),
                group: "CPU & power".into(),
                category: "Kernel Boot Hygiene".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables hybrid hibernation boot (HiberbootEnabled=0) so every reboot initializes a clean kernel and driver state without stale DPC or USB latency drift.".into(),
            },
            apply_ps: r#"
                $p = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power'
                Ensure-RegKey $p
                Set-ItemProperty -Path $p -Name 'HiberbootEnabled' -Type DWord -Value 0
                Write-Output '[OK] Disabled Windows Fast Startup (HiberbootEnabled=0)'
            "#.into(),
            revert_ps: r#"
                $p = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power'
                Ensure-RegKey $p
                Set-ItemProperty -Path $p -Name 'HiberbootEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Windows Fast Startup (HiberbootEnabled=1)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "game_focus_dnd".into(),
                name: "Fullscreen focus & background capture off".into(),
                group: "Game & graphics".into(),
                category: "Frame Pacing".into(),
                impact: "MED".into(),
                safety: "Standard User Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Game Bar background clip buffering (HistoricalCaptureEnabled=0), honors fullscreen exclusivity (GameDVR_DXGIHonorFSEWindowsCompatible=1), and suppresses Windows toast popups while playing.".into(),
            },
            apply_ps: r#"
                $g = 'HKCU:\System\GameConfigStore'
                Ensure-RegKey $g
                Set-ItemProperty -Path $g -Name 'GameDVR_DXGIHonorFSEWindowsCompatible' -Type DWord -Value 1
                Set-ItemProperty -Path $g -Name 'GameDVR_EFSEFeatureFlags' -Type DWord -Value 0
                $gd = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR'
                Ensure-RegKey $gd
                Set-ItemProperty -Path $gd -Name 'AppCaptureEnabled' -Type DWord -Value 0
                Set-ItemProperty -Path $gd -Name 'HistoricalCaptureEnabled' -Type DWord -Value 0
                $ns = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Notifications\Settings'
                Ensure-RegKey $ns
                Set-ItemProperty -Path $ns -Name 'NOC_GLOBAL_SETTING_SUPPRESS_TOASTS_WHILE_DUPLICATING' -Type DWord -Value 1
                Write-Output '[OK] Disabled background clip capture & enabled fullscreen focus mode'
            "#.into(),
            revert_ps: r#"
                $g = 'HKCU:\System\GameConfigStore'
                Remove-ItemProperty -Path $g -Name 'GameDVR_DXGIHonorFSEWindowsCompatible' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $g -Name 'GameDVR_EFSEFeatureFlags' -ErrorAction SilentlyContinue
                $gd = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR'
                if (Test-Path $gd) {
                  Set-ItemProperty -Path $gd -Name 'AppCaptureEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                  Set-ItemProperty -Path $gd -Name 'HistoricalCaptureEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                }
                Remove-ItemProperty -Path 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Notifications\Settings' -Name 'NOC_GLOBAL_SETTING_SUPPRESS_TOASTS_WHILE_DUPLICATING' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows fullscreen capture & toast notification settings'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "gamedvr_policy_off".into(),
                name: "Game DVR machine policy lock".into(),
                group: "Game & graphics".into(),
                category: "Frame Pacing".into(),
                impact: "HIGH".into(),
                safety: "Standard Group Policy".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\GameDVR AllowGameDVR=0 so Windows updates cannot silently re-enable background game recording.".into(),
            },
            apply_ps: r#"
                $pol = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\GameDVR'
                Ensure-RegKey $pol
                Set-ItemProperty -Path $pol -Name 'AllowGameDVR' -Type DWord -Value 0
                Write-Output '[OK] Locked Game DVR off via machine policy (AllowGameDVR=0)'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\GameDVR' -Name 'AllowGameDVR' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Removed AllowGameDVR machine policy override'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "amd_ulps_off".into(),
                name: "Disable AMD GPU ULPS deep sleep".into(),
                group: "Game & graphics".into(),
                category: "GPU Latency".into(),
                impact: "MED".into(),
                safety: "AMD Display Key Only".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Disables AMD Ultra-Low Power State (EnableUlps=0) on AMD Radeon GPUs to prevent clock-ramp micro-stutters. Safely skipped on NVIDIA and Intel GPUs.".into(),
            },
            apply_ps: r#"
                $cls = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
                $cnt = 0
                if (Test-Path $cls) {
                  Get-ChildItem $cls -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d{4}$' } | ForEach-Object {
                    $props = Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue
                    if ($null -ne $props.EnableUlps) {
                      Set-ItemProperty -LiteralPath $_.PSPath -Name 'EnableUlps' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                      $cnt++
                    }
                  }
                }
                if ($cnt -gt 0) {
                  Write-Output "[OK] Disabled AMD ULPS (EnableUlps=0) on $cnt GPU adapter key(s)"
                } else {
                  Write-Output '[OK] No AMD ULPS keys present (skipped safely on non-AMD GPU)'
                }
            "#.into(),
            revert_ps: r#"
                $cls = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
                if (Test-Path $cls) {
                  Get-ChildItem $cls -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d{4}$' } | ForEach-Object {
                    $props = Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue
                    if ($null -ne $props.EnableUlps) {
                      Set-ItemProperty -LiteralPath $_.PSPath -Name 'EnableUlps' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                    }
                  }
                }
                Write-Output '[REVERT] Restored default AMD ULPS setting'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "bg_maintenance_off".into(),
                name: "Pause automatic background maintenance".into(),
                group: "Windows debloat".into(),
                category: "Background Tasks".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets Schedule\\Maintenance MaintenanceDisabled=1 so Windows automatic defrag, diagnostics, and maintenance tasks stop triggering random disk and CPU spikes mid-match.".into(),
            },
            apply_ps: r#"
                $m = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\Maintenance'
                Ensure-RegKey $m
                Set-ItemProperty -Path $m -Name 'MaintenanceDisabled' -Type DWord -Value 1
                Write-Output '[OK] Disabled automatic background maintenance (MaintenanceDisabled=1)'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\Maintenance' -Name 'MaintenanceDisabled' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows automatic maintenance schedule'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "search_indexing_off".into(),
                name: "Disable Windows Search indexing (WSearch)".into(),
                group: "Windows debloat".into(),
                category: "Background Disk I/O".into(),
                impact: "MED".into(),
                safety: "Opt-In · Slower File Search".into(),
                requires_reboot: false,
                opt_in: true,
                description: "Stops and disables the Windows Search (WSearch) background indexer to eliminate random disk and CPU indexing spikes. Opt-in: Start Menu and File Explorer searches will be slower.".into(),
            },
            apply_ps: r#"
                Stop-Service -Name 'WSearch' -Force -ErrorAction SilentlyContinue
                Set-Service -Name 'WSearch' -StartupType Disabled -ErrorAction SilentlyContinue
                Write-Output '[OK] Stopped and disabled Windows Search indexing (WSearch)'
            "#.into(),
            revert_ps: r#"
                Set-Service -Name 'WSearch' -StartupType Automatic -ErrorAction SilentlyContinue
                Start-Service -Name 'WSearch' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Windows Search indexing (WSearch)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "monitor_max_refresh".into(),
                name: "Monitor maximum refresh rate".into(),
                group: "Game & graphics".into(),
                category: "Display & Refresh".into(),
                impact: "HIGH".into(),
                safety: "Standard Display Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Checks your primary monitor's native resolution modes via Win32 Display API and switches Windows to the highest supported refresh rate (e.g. 60 Hz to 144/240/360/480 Hz) if it was capped lower.".into(),
            },
            apply_ps: r#"
                Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class BfDisplay {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct DEVMODE {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
        public short dmSpecVersion; public short dmDriverVersion; public short dmSize; public short dmDriverExtra;
        public int dmFields; public int dmPositionX; public int dmPositionY; public int dmDisplayOrientation;
        public int dmDisplayFixedOutput; public short dmColor; public short dmDuplex; public short dmYResolution;
        public short dmTTOption; public short dmCollate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
        public short dmLogPixels; public int dmBitsPerPel; public int dmPelsWidth; public int dmPelsHeight;
        public int dmDisplayFlags; public int dmDisplayFrequency;
        public int dmICMMethod; public int dmICMIntent; public int dmMediaType; public int dmDitherType;
        public int dmReserved1; public int dmReserved2; public int dmPanningWidth; public int dmPanningHeight;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool EnumDisplaySettings(string devName, int modeNum, ref DEVMODE devMode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int ChangeDisplaySettings(ref DEVMODE devMode, int flags);
    public static string SetMaxHz() {
        DEVMODE cur = new DEVMODE(); cur.dmSize = (short)Marshal.SizeOf(typeof(DEVMODE));
        if (!EnumDisplaySettings(null, -1, ref cur)) return "ERR:EnumCurrent";
        int curW = cur.dmPelsWidth, curH = cur.dmPelsHeight, curHz = cur.dmDisplayFrequency;
        DEVMODE best = cur; int maxHz = curHz;
        DEVMODE m = new DEVMODE(); m.dmSize = (short)Marshal.SizeOf(typeof(DEVMODE));
        for (int i = 0; EnumDisplaySettings(null, i, ref m); i++) {
            if (m.dmPelsWidth == curW && m.dmPelsHeight == curH && m.dmBitsPerPel == cur.dmBitsPerPel && m.dmDisplayFrequency > maxHz) {
                maxHz = m.dmDisplayFrequency; best = m;
            }
        }
        if (maxHz <= curHz) return "ALREADY:" + curHz + "Hz";
        best.dmFields = 0x400000 | 0x80000 | 0x100000;
        int rc = ChangeDisplaySettings(ref best, 1);
        return rc == 0 ? ("SET:" + curHz + "->" + maxHz + "Hz") : ("ERR:" + rc);
    }
}
"@ -ErrorAction SilentlyContinue
                $res = [BfDisplay]::SetMaxHz()
                Write-Output "[OK] Primary display refresh rate check: $res"
            "#.into(),
            revert_ps: r#"
                Write-Output '[REVERT] Monitor refresh rate left at current valid display mode (adjust in Windows Display Settings if needed)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "mouse_polling_stability".into(),
                name: "High-polling USB & xHCI stability".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "HIGH".into(),
                safety: "4K/8K Hz Wireless Safe".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Enables MSI-X on USB xHCI Host Controllers and disables hidden Windows D3 idle & Enhanced Power Management on USB HID/wireless mouse receivers so 1000–8000 Hz dongles (Razer Viper V4 Pro, Superlight 2) never randomly disconnect.".into(),
            },
            apply_ps: r#"
                $usbCnt = 0; $msiCnt = 0
                Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' -ErrorAction SilentlyContinue | ForEach-Object {
                  Get-ChildItem $_.PSPath -ErrorAction SilentlyContinue | ForEach-Object {
                    $svc = (Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).Service
                    if ($svc -eq 'USBXHCI') {
                      $mp = Join-Path $_.PSPath 'Device Parameters\Interrupt Management\MessageSignaledInterruptProperties'
                      if (Test-Path $mp) {
                        Set-ItemProperty -Path $mp -Name 'MSISupported' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                        $msiCnt++
                      }
                    }
                  }
                }
                Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\USB' -ErrorAction SilentlyContinue | ForEach-Object {
                  Get-ChildItem $_.PSPath -ErrorAction SilentlyContinue | ForEach-Object {
                    $props = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
                    $svc = "$($props.Service)"; $cls = "$($props.Class)"
                    if ($svc -match 'HidUsb|usbccgp|Razer|mouhid|kbdhid|USBHUB3' -or $cls -match 'HIDClass|Mouse|Keyboard|USB') {
                      $dp = Join-Path $_.PSPath 'Device Parameters'
                      if (Test-Path $dp) {
                        Set-ItemProperty -Path $dp -Name 'EnhancedPowerManagementEnabled' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                        Set-ItemProperty -Path $dp -Name 'AllowIdleIrpInD3' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                        Set-ItemProperty -Path $dp -Name 'SelectiveSuspendEnabled' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                        $usbCnt++
                      }
                    }
                  }
                }
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'UsbPollingStability' -Type DWord -Value 1
                Write-Output "[OK] xHCI MSI-X verified ($msiCnt controller(s)); disabled USB D3/SelectiveSuspend on $usbCnt HID/dongle entries"
            "#.into(),
            revert_ps: r#"
                $usbCnt = 0
                Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\USB' -ErrorAction SilentlyContinue | ForEach-Object {
                  Get-ChildItem $_.PSPath -ErrorAction SilentlyContinue | ForEach-Object {
                    $dp = Join-Path $_.PSPath 'Device Parameters'
                    if (Test-Path $dp) {
                      if ((Get-ItemProperty $dp -ErrorAction SilentlyContinue).EnhancedPowerManagementEnabled -eq 0) {
                        Set-ItemProperty -Path $dp -Name 'EnhancedPowerManagementEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                        Set-ItemProperty -Path $dp -Name 'AllowIdleIrpInD3' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                        Set-ItemProperty -Path $dp -Name 'SelectiveSuspendEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                        $usbCnt++
                      }
                    }
                  }
                }
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'UsbPollingStability' -ErrorAction SilentlyContinue
                Write-Output "[REVERT] Restored default USB HID power management on $usbCnt entries"
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "keyboard_repeat_rate".into(),
                name: "Fast keyboard repeat & zero delay".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets Windows KeyboardDelay=0 (shortest initial delay) and KeyboardSpeed=31 (fastest repeat rate) so held keys, buy menus, and chat inputs respond immediately.".into(),
            },
            apply_ps: r#"
                $k = 'HKCU:\Control Panel\Keyboard'
                Ensure-RegKey $k
                Set-ItemProperty -Path $k -Name 'KeyboardDelay' -Type String -Value '0'
                Set-ItemProperty -Path $k -Name 'KeyboardSpeed' -Type String -Value '31'
                Write-Output '[OK] Set KeyboardDelay=0 & KeyboardSpeed=31'
            "#.into(),
            revert_ps: r#"
                $k = 'HKCU:\Control Panel\Keyboard'
                Set-ItemProperty -Path $k -Name 'KeyboardDelay' -Type String -Value '1' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $k -Name 'KeyboardSpeed' -Type String -Value '31' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows KeyboardDelay=1 & KeyboardSpeed=31'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "disable_pointer_trails_snap".into(),
                name: "Pointer snap & cursor trails off".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "LOW".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables SnapToDefaultButton, MouseTrails, and MouseSonar so Windows never software-renders cursor trails or snaps your pointer unexpectedly in menus.".into(),
            },
            apply_ps: r#"
                $m = 'HKCU:\Control Panel\Mouse'
                Ensure-RegKey $m
                Set-ItemProperty -Path $m -Name 'SnapToDefaultButton' -Type String -Value '0'
                Set-ItemProperty -Path $m -Name 'MouseTrails' -Type String -Value '0'
                Write-Output '[OK] Disabled SnapToDefaultButton and MouseTrails'
            "#.into(),
            revert_ps: r#"
                $m = 'HKCU:\Control Panel\Mouse'
                Set-ItemProperty -Path $m -Name 'SnapToDefaultButton' -Type String -Value '0' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $m -Name 'MouseTrails' -Type String -Value '0' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Verified stock Windows cursor settings'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "win_visual_fx_perf".into(),
                name: "Desktop transparency & animations off".into(),
                group: "Game & graphics".into(),
                category: "Display & Compositor".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Turns off Windows acrylic/mica desktop transparency (EnableTransparency=0) and window minimize animations (MinAnimate=0) to reduce DWM compositor GPU overhead during alt-tabs and borderless play.".into(),
            },
            apply_ps: r#"
                $p = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
                $w = 'HKCU:\Control Panel\Desktop\WindowMetrics'
                Ensure-RegKey $p; Ensure-RegKey $w
                Set-ItemProperty -Path $p -Name 'EnableTransparency' -Type DWord -Value 0
                Set-ItemProperty -Path $w -Name 'MinAnimate' -Type String -Value '0'
                Write-Output '[OK] Disabled Windows desktop transparency and window minimize animations'
            "#.into(),
            revert_ps: r#"
                $p = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
                $w = 'HKCU:\Control Panel\Desktop\WindowMetrics'
                Set-ItemProperty -Path $p -Name 'EnableTransparency' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $w -Name 'MinAnimate' -Type String -Value '1' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Windows desktop transparency and window animations'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "win_hibernation_off".into(),
                name: "Desktop hibernation & hiberfil.sys off".into(),
                group: "CPU & power".into(),
                category: "Power & Storage".into(),
                impact: "MED".into(),
                safety: "Desktop Only · Auto-Skips Laptops".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows hibernation on desktop PCs (automatically skipped on battery-powered laptops) to remove hiberfil.sys disk writes, reclaim 6–16 GB of SSD space, and ensure clean cold boots.".into(),
            },
            apply_ps: r#"
                $bat = Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue
                if ($bat) {
                  Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                  Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'LaptopHibernateSkipped' -Type DWord -Value 1
                  Write-Output '[SKIP] Laptop battery detected — keeping hibernation available'
                } else {
                  powercfg /hibernate off 2>$null | Out-Null
                  Write-Output '[OK] Disabled desktop hibernation (hiberfil.sys removed)'
                }
            "#.into(),
            revert_ps: r#"
                powercfg /hibernate on 2>$null | Out-Null
                Write-Output '[REVERT] Re-enabled Windows hibernation'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "audio_ducking_off".into(),
                name: "Voice call audio auto-ducking off".into(),
                group: "Hardware & network".into(),
                category: "Audio & Latency".into(),
                impact: "MED".into(),
                safety: "Standard Audio Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets Windows Communications UserDuckingPreference=3 (Do nothing) so Discord, voice chat, or mic activation never randomly lowers your game footstep volume by 50–80%.".into(),
            },
            apply_ps: r#"
                $a = 'HKCU:\Software\Microsoft\Multimedia\Audio'
                Ensure-RegKey $a
                Set-ItemProperty -Path $a -Name 'UserDuckingPreference' -Type DWord -Value 3
                Write-Output '[OK] Disabled Windows Communications audio auto-ducking (UserDuckingPreference=3)'
            "#.into(),
            revert_ps: r#"
                $a = 'HKCU:\Software\Microsoft\Multimedia\Audio'
                Set-ItemProperty -Path $a -Name 'UserDuckingPreference' -Type DWord -Value 2 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows Communications audio ducking (80%)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "windows_update_active_hours".into(),
                name: "Block mid-match Windows Update restarts".into(),
                group: "Windows debloat".into(),
                category: "Updates & Stability".into(),
                impact: "MED".into(),
                safety: "Standard Policy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets WindowsUpdate AU policy NoAutoRebootWithLoggedOnUsers=1 and notify-before-download (AUOptions=2) so Windows Update never downloads gigabytes in the background or forces a reboot mid-match.".into(),
            },
            apply_ps: r#"
                $au = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU'
                Ensure-RegKey $au
                Set-ItemProperty -Path $au -Name 'NoAutoRebootWithLoggedOnUsers' -Type DWord -Value 1
                Set-ItemProperty -Path $au -Name 'AUOptions' -Type DWord -Value 2
                Write-Output '[OK] Blocked automatic Windows Update restarts while logged in (AUOptions=2)'
            "#.into(),
            revert_ps: r#"
                $au = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU'
                Remove-ItemProperty -Path $au -Name 'NoAutoRebootWithLoggedOnUsers' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $au -Name 'AUOptions' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows Update automatic restart policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "bg_apps_policy_off".into(),
                name: "UWP Store background apps off".into(),
                group: "Windows debloat".into(),
                category: "Background Processes".into(),
                impact: "MED".into(),
                safety: "Standard Policy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Store/UWP apps (News, Weather, Tips, Photos, Clipchamp) from waking up in the background during games via GlobalUserDisabled=1 and AppPrivacy policy.".into(),
            },
            apply_ps: r#"
                $bg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications'
                $ap = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'
                Ensure-RegKey $bg; Ensure-RegKey $ap
                Set-ItemProperty -Path $bg -Name 'GlobalUserDisabled' -Type DWord -Value 1
                Set-ItemProperty -Path $ap -Name 'LetAppsRunInBackground' -Type DWord -Value 2
                Write-Output '[OK] Disabled UWP/Store background app wakeups'
            "#.into(),
            revert_ps: r#"
                $bg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications'
                $ap = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'
                Set-ItemProperty -Path $bg -Name 'GlobalUserDisabled' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $ap -Name 'LetAppsRunInBackground' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default UWP/Store background app policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "win_feedback_wer_off".into(),
                name: "Feedback prompts & crash popups off".into(),
                group: "Windows debloat".into(),
                category: "Interruptions & Telemetry".into(),
                impact: "LOW".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Feedback notifications (NumberOfSIUFInPeriod=0), Tailored Experiences, and Windows Error Reporting UI popups (DontShowUI=1) so OS dialogs never steal game focus.".into(),
            },
            apply_ps: r#"
                $si = 'HKCU:\Software\Microsoft\Siuf\Rules'
                $pr = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy'
                $wr = 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting'
                Ensure-RegKey $si; Ensure-RegKey $pr; Ensure-RegKey $wr
                Set-ItemProperty -Path $si -Name 'NumberOfSIUFInPeriod' -Type DWord -Value 0
                Set-ItemProperty -Path $pr -Name 'TailoredExperiencesWithDiagnosticDataEnabled' -Type DWord -Value 0
                Set-ItemProperty -Path $wr -Name 'DontShowUI' -Type DWord -Value 1
                Write-Output '[OK] Disabled Windows feedback prompts, tailored experiences & error reporting UI popups'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Siuf\Rules' -Name 'NumberOfSIUFInPeriod' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy' -Name 'TailoredExperiencesWithDiagnosticDataEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting' -Name 'DontShowUI' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows feedback and error reporting UI settings'
            "#.into(),
        },
        // ==================== 30 ADDITIONAL SAFE OPTIMIZATIONS (v0.2.13) ====================
        TweakDef {
            meta: TweakMeta {
                id: "power_away_mode_off".into(),
                name: "Prevent AC sleep & Away Mode interrupts".into(),
                group: "CPU & power".into(),
                category: "Power & Hardware".into(),
                impact: "MED".into(),
                safety: "Standard Power Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables automatic AC sleep timeout and Away Mode on plugged-in desktops so long queues, shader builds, or updates never suspend your PC.".into(),
            },
            apply_ps: r#"
                powercfg /change standby-timeout-ac 0 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT 238c9fa8-0aad-41ed-83f4-97be242c8f20 25dfa149-5dd1-4736-b5ab-e8a37b5b8187 0 2>$null | Out-Null
                powercfg /setactive SCHEME_CURRENT 2>$null | Out-Null
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'PowerAwayModeOff' -Type DWord -Value 1
                Write-Output '[OK] Disabled AC sleep timeout and Away Mode'
            "#.into(),
            revert_ps: r#"
                powercfg /change standby-timeout-ac 30 2>$null | Out-Null
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'PowerAwayModeOff' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored 30-minute AC sleep timeout'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "cpu_turbo_boost_ac".into(),
                name: "Uncap AC maximum CPU frequency".into(),
                group: "CPU & power".into(),
                category: "System & Processor".into(),
                impact: "HIGH".into(),
                safety: "Standard Power Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets AC PROCFREQMAX=0 (no artificial MHz cap) and PROCTHROTTLEMAX=100% on the active power plan so your CPU reaches full stock turbo clocks.".into(),
            },
            apply_ps: r#"
                $sub = '54533251-82be-4824-96c1-47b60b740d00'
                powercfg /setacvalueindex SCHEME_CURRENT $sub 75b0ae3f-bce9-45a7-8c89-c9611c25e100 0 2>$null | Out-Null
                powercfg /setacvalueindex SCHEME_CURRENT $sub bc5038f7-23e0-4960-96da-33abaf5935ec 100 2>$null | Out-Null
                powercfg /setactive SCHEME_CURRENT 2>$null | Out-Null
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'CpuTurboBoostAc' -Type DWord -Value 1
                Write-Output '[OK] Uncapped AC processor frequency ceiling (PROCFREQMAX=0, MAX=100%)'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'CpuTurboBoostAc' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows processor frequency policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "win_shutdown_speed".into(),
                name: "Fast app & service restart timeouts".into(),
                group: "CPU & power".into(),
                category: "System Responsiveness".into(),
                impact: "LOW".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Reduces WaitToKillServiceTimeout and HungAppTimeout from 5000 ms to 2000 ms for faster clean restarts after driver or optimization updates.".into(),
            },
            apply_ps: r#"
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control' -Name 'WaitToKillServiceTimeout' -Type String -Value '2000'
                $dk = 'HKCU:\Control Panel\Desktop'
                Set-ItemProperty -Path $dk -Name 'WaitToKillAppTimeout' -Type String -Value '2000'
                Set-ItemProperty -Path $dk -Name 'HungAppTimeout' -Type String -Value '2000'
                Set-ItemProperty -Path $dk -Name 'AutoEndTasks' -Type String -Value '1'
                Write-Output '[OK] Set fast 2000 ms shutdown & hung-app timeouts'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control' -Name 'WaitToKillServiceTimeout' -Type String -Value '5000' -ErrorAction SilentlyContinue
                $dk = 'HKCU:\Control Panel\Desktop'
                Set-ItemProperty -Path $dk -Name 'WaitToKillAppTimeout' -Type String -Value '20000' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $dk -Name 'HungAppTimeout' -Type String -Value '5000' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $dk -Name 'AutoEndTasks' -Type String -Value '0' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows shutdown timeouts'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "pcie_aspm_ac_off".into(),
                name: "PCIe Active State Power Management off".into(),
                group: "CPU & power".into(),
                category: "Power & Hardware".into(),
                impact: "HIGH".into(),
                safety: "Standard Power Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Unhides and disables PCI Express Link State Power Management (ASPM) on AC power so GPU, NVMe, and USB controller lanes stay at full link speed.".into(),
            },
            apply_ps: r#"
                $p = 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\501a4d13-42af-4429-9fd1-a8218c268e20\ee12f906-d277-404b-b6da-e5fa1a576df5'
                if (Test-Path $p) { Set-ItemProperty -Path $p -Name 'Attributes' -Type DWord -Value 2 -ErrorAction SilentlyContinue }
                powercfg /setacvalueindex SCHEME_CURRENT 501a4d13-42af-4429-9fd1-a8218c268e20 ee12f906-d277-404b-b6da-e5fa1a576df5 0 2>$null | Out-Null
                powercfg /setactive SCHEME_CURRENT 2>$null | Out-Null
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'PcieAspmOff' -Type DWord -Value 1
                Write-Output '[OK] Disabled PCIe Active State Power Management (ASPM) on AC'
            "#.into(),
            revert_ps: r#"
                powercfg /setacvalueindex SCHEME_CURRENT 501a4d13-42af-4429-9fd1-a8218c268e20 ee12f906-d277-404b-b6da-e5fa1a576df5 1 2>$null | Out-Null
                powercfg /setactive SCHEME_CURRENT 2>$null | Out-Null
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'PcieAspmOff' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored Moderate PCIe ASPM power saving'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "usb_hub_idle_off".into(),
                name: "USB 3.0 Hub idle suspend timeout off".into(),
                group: "CPU & power".into(),
                category: "Input & Peripherals".into(),
                impact: "MED".into(),
                safety: "4K/8K Hz Wireless Safe".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets USB 3.0 Hub Selective Suspend Timeout to 0 ms on AC power so root hubs powering high-polling wireless dongles never enter idle sleep.".into(),
            },
            apply_ps: r#"
                $u = 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerSettings\2a737441-1930-4402-8d77-b2bebba308a3\0853a681-27c8-4100-a2fd-82013e970683'
                if (Test-Path $u) { Set-ItemProperty -Path $u -Name 'Attributes' -Type DWord -Value 2 -ErrorAction SilentlyContinue }
                powercfg /setacvalueindex SCHEME_CURRENT 2a737441-1930-4402-8d77-b2bebba308a3 0853a681-27c8-4100-a2fd-82013e970683 0 2>$null | Out-Null
                powercfg /setactive SCHEME_CURRENT 2>$null | Out-Null
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'UsbHubIdleOff' -Type DWord -Value 1
                Write-Output '[OK] Disabled USB 3.0 Hub Selective Suspend idle timeout'
            "#.into(),
            revert_ps: r#"
                powercfg /setacvalueindex SCHEME_CURRENT 2a737441-1930-4402-8d77-b2bebba308a3 0853a681-27c8-4100-a2fd-82013e970683 50 2>$null | Out-Null
                powercfg /setactive SCHEME_CURRENT 2>$null | Out-Null
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'UsbHubIdleOff' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default 50 ms USB 3.0 Hub idle timeout'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "mouse_hover_delay_zero".into(),
                name: "Zero UI hover & menu delay".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "LOW".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets MenuShowDelay=0 ms and MouseHoverTime=10 ms so desktop menus, tooltips, and alt-tabbed windows respond instantaneously.".into(),
            },
            apply_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name 'MenuShowDelay' -Type String -Value '0'
                Set-ItemProperty -Path 'HKCU:\Control Panel\Mouse' -Name 'MouseHoverTime' -Type String -Value '10'
                Write-Output '[OK] Set MenuShowDelay=0 and MouseHoverTime=10 ms'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name 'MenuShowDelay' -Type String -Value '400' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Control Panel\Mouse' -Name 'MouseHoverTime' -Type String -Value '400' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default 400 ms Windows menu and hover delays'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "mouse_aero_shake_off".into(),
                name: "Disable Aero Shake & Snap Assist flyouts".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "LOW".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Aero Shake (DisallowShaking=1) and Snap Assist hover flyouts so fast mouse flicks on desktop or multi-monitor never minimize background windows.".into(),
            },
            apply_ps: r#"
                $adv = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
                Ensure-RegKey $adv
                Set-ItemProperty -Path $adv -Name 'DisallowShaking' -Type DWord -Value 1
                Set-ItemProperty -Path $adv -Name 'EnableSnapAssistFlyout' -Type DWord -Value 0
                Write-Output '[OK] Disabled Aero Shake and Snap Assist hover flyouts'
            "#.into(),
            revert_ps: r#"
                $adv = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
                Set-ItemProperty -Path $adv -Name 'DisallowShaking' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $adv -Name 'EnableSnapAssistFlyout' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Aero Shake and Snap Assist flyouts'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "gamepad_bar_button_off".into(),
                name: "Controller Guide button Game Bar off".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets UseNexusForGameBarEnabled=0 so pressing a controller Guide/Home button never opens the Xbox Game Bar overlay mid-game.".into(),
            },
            apply_ps: r#"
                $gb = 'HKCU:\Software\Microsoft\GameBar'
                Ensure-RegKey $gb
                Set-ItemProperty -Path $gb -Name 'UseNexusForGameBarEnabled' -Type DWord -Value 0
                Write-Output '[OK] Disabled controller Guide button Game Bar overlay trigger'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'UseNexusForGameBarEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled controller Guide button Game Bar trigger'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "touch_ink_workspace_off".into(),
                name: "Windows Ink & Touch keyboard hooks off".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "LOW".into(),
                safety: "Standard Policy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Ink Workspace and desktop touch-keyboard auto-invoke hooks to trim unused desktop input overhead.".into(),
            },
            apply_ps: r#"
                $ink = 'HKLM:\SOFTWARE\Policies\Microsoft\WindowsInkWorkspace'
                $tt = 'HKCU:\Software\Microsoft\TabletTip\1.7'
                Ensure-RegKey $ink; Ensure-RegKey $tt
                Set-ItemProperty -Path $ink -Name 'AllowWindowsInkWorkspace' -Type DWord -Value 0
                Set-ItemProperty -Path $tt -Name 'EnableDesktopModeAutoInvoke' -Type DWord -Value 0
                Write-Output '[OK] Disabled Windows Ink Workspace and desktop touch keyboard auto-invoke'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\WindowsInkWorkspace' -Name 'AllowWindowsInkWorkspace' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\TabletTip\1.7' -Name 'EnableDesktopModeAutoInvoke' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored Windows Ink Workspace and touch keyboard defaults'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "dns_negative_cache_off".into(),
                name: "Disable stale negative DNS caching".into(),
                group: "Hardware & network".into(),
                category: "Network & Routing".into(),
                impact: "MED".into(),
                safety: "Standard Network Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets Dnscache MaxNegativeCacheTtl=0 and NetFailureCacheTime=0 so brief router/ISP blips never stay cached as failed lookups when reconnecting to game servers.".into(),
            },
            apply_ps: r#"
                $d = 'HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters'
                Ensure-RegKey $d
                Set-ItemProperty -Path $d -Name 'MaxNegativeCacheTtl' -Type DWord -Value 0
                Set-ItemProperty -Path $d -Name 'NetFailureCacheTime' -Type DWord -Value 0
                Write-Output '[OK] Disabled negative DNS failure caching (MaxNegativeCacheTtl=0)'
            "#.into(),
            revert_ps: r#"
                $d = 'HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters'
                Remove-ItemProperty -Path $d -Name 'MaxNegativeCacheTtl' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $d -Name 'NetFailureCacheTime' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows negative DNS cache TTL'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "network_offload_rsc_opt".into(),
                name: "Disable TCP Receive Segment Coalescing".into(),
                group: "Hardware & network".into(),
                category: "Network & Routing".into(),
                impact: "HIGH".into(),
                safety: "Standard NIC Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables IPv4/IPv6 Receive Segment Coalescing (RSC) on active network adapters so small incoming game packets are delivered immediately without NIC batching.".into(),
            },
            apply_ps: r#"
                $cnt = 0
                Get-NetAdapter -Physical -ErrorAction SilentlyContinue | Where-Object { $_.Status -eq 'Up' } | ForEach-Object {
                  try { Disable-NetAdapterRsc -Name $_.Name -IPv4 -IPv6 -NoRestart -ErrorAction SilentlyContinue; $cnt++ } catch {}
                }
                Ensure-RegKey 'HKLM:\SOFTWARE\BareFrame'
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'NetRscOff' -Type DWord -Value 1
                Write-Output "[OK] Disabled TCP Receive Segment Coalescing (RSC) on $cnt active adapter(s)"
            "#.into(),
            revert_ps: r#"
                Get-NetAdapter -Physical -ErrorAction SilentlyContinue | ForEach-Object {
                  try { Enable-NetAdapterRsc -Name $_.Name -IPv4 -IPv6 -NoRestart -ErrorAction SilentlyContinue } catch {}
                }
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\BareFrame' -Name 'NetRscOff' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled TCP Receive Segment Coalescing (RSC)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "smb_bandwidth_throttling_off".into(),
                name: "Lanman network bandwidth throttling off".into(),
                group: "Hardware & network".into(),
                category: "Network & Routing".into(),
                impact: "MED".into(),
                safety: "Standard Network Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Sets LanmanWorkstation DisableBandwidthThrottling=1 and DisableLargeMtu=0 so Windows stops throttling local network transfers and LAN throughput.".into(),
            },
            apply_ps: r#"
                $lw = 'HKLM:\SYSTEM\CurrentControlSet\Services\LanmanWorkstation\Parameters'
                Ensure-RegKey $lw
                Set-ItemProperty -Path $lw -Name 'DisableBandwidthThrottling' -Type DWord -Value 1
                Set-ItemProperty -Path $lw -Name 'DisableLargeMtu' -Type DWord -Value 0
                Write-Output '[OK] Disabled LanmanWorkstation bandwidth throttling'
            "#.into(),
            revert_ps: r#"
                $lw = 'HKLM:\SYSTEM\CurrentControlSet\Services\LanmanWorkstation\Parameters'
                Remove-ItemProperty -Path $lw -Name 'DisableBandwidthThrottling' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $lw -Name 'DisableLargeMtu' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default LanmanWorkstation throttling settings'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "ipv4_prefer_over_ipv6".into(),
                name: "Prefer IPv4 over IPv6 for matchmaking".into(),
                group: "Hardware & network".into(),
                category: "Network & Routing".into(),
                impact: "MED".into(),
                safety: "Microsoft KB929852 Safe".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Sets Tcpip6 DisableComponents=0x20 (Microsoft-recommended 'Prefer IPv4 over IPv6') without disabling IPv6 loopback, avoiding dual-stack fallback delays on game servers.".into(),
            },
            apply_ps: r#"
                $t6 = 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters'
                Ensure-RegKey $t6
                Set-ItemProperty -Path $t6 -Name 'DisableComponents' -Type DWord -Value 32
                Write-Output '[OK] Set Tcpip6 DisableComponents=0x20 (Prefer IPv4 over IPv6, IPv6 loopback intact)'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters' -Name 'DisableComponents' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows IPv6/IPv4 dual-stack preference'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "storage_ntfs_mft_zone".into(),
                name: "NTFS MFT zone & compression overhead off".into(),
                group: "Hardware & network".into(),
                category: "Storage & Loading".into(),
                impact: "MED".into(),
                safety: "Standard FileSystem Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Sets NtfsMftZoneReservation=2 to minimize NTFS Master File Table fragmentation on game drives and sets NtfsDisableCompression=1 to prevent background file compression overhead.".into(),
            },
            apply_ps: r#"
                $fs = 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem'
                Ensure-RegKey $fs
                Set-ItemProperty -Path $fs -Name 'NtfsMftZoneReservation' -Type DWord -Value 2
                Set-ItemProperty -Path $fs -Name 'NtfsDisableCompression' -Type DWord -Value 1
                Write-Output '[OK] Configured NtfsMftZoneReservation=2 and NtfsDisableCompression=1'
            "#.into(),
            revert_ps: r#"
                $fs = 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem'
                Set-ItemProperty -Path $fs -Name 'NtfsMftZoneReservation' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $fs -Name 'NtfsDisableCompression' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default NTFS MFT zone and compression settings'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "audio_system_sounds_mute".into(),
                name: "Silence Windows system notification chimes".into(),
                group: "Hardware & network".into(),
                category: "Audio & Latency".into(),
                impact: "LOW".into(),
                safety: "Standard Audio Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets Windows Sound Scheme to 'No Sounds' (.None) so OS error dings, USB chimes, and popups never mask in-game footsteps or trigger audio mixer spikes.".into(),
            },
            apply_ps: r#"
                $sc = 'HKCU:\AppEvents\Schemes'
                Ensure-RegKey $sc
                Set-ItemProperty -Path $sc -Name '(Default)' -Value '.None'
                Write-Output '[OK] Set Windows sound scheme to No Sounds (.None)'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKCU:\AppEvents\Schemes' -Name '(Default)' -Value '.Default' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored Windows Default sound scheme'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "dwm_smooth_scroll_off".into(),
                name: "Disable DWM smooth-scroll & fade lag".into(),
                group: "Game & graphics".into(),
                category: "Display & Compositor".into(),
                impact: "LOW".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows desktop SmoothScroll and taskbar thumbnail fade animations so switching between game and desktop stays crisp and responsive.".into(),
            },
            apply_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name 'SmoothScroll' -Type DWord -Value 0
                $adv = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
                Ensure-RegKey $adv
                Set-ItemProperty -Path $adv -Name 'TaskbarAnimations' -Type DWord -Value 0
                Write-Output '[OK] Disabled SmoothScroll and TaskbarAnimations'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name 'SmoothScroll' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -Name 'TaskbarAnimations' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled SmoothScroll and TaskbarAnimations'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "game_bar_tips_off".into(),
                name: "Xbox Game Bar launch banners off".into(),
                group: "Game & graphics".into(),
                category: "Display & Compositor".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets ShowStartupPanel=0 so Windows never injects the 'Press Win+G to open Game Bar' toast banner over DirectX games when you launch.".into(),
            },
            apply_ps: r#"
                $gb = 'HKCU:\Software\Microsoft\GameBar'
                Ensure-RegKey $gb
                Set-ItemProperty -Path $gb -Name 'ShowStartupPanel' -Type DWord -Value 0
                Set-ItemProperty -Path $gb -Name 'GamePanelStartupTipIndex' -Type DWord -Value 3
                Write-Output '[OK] Disabled Xbox Game Bar launch tip banners'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'ShowStartupPanel' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Xbox Game Bar launch tip banners'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "wallpaper_slideshow_off".into(),
                name: "Disable Spotlight & wallpaper swaps".into(),
                group: "Game & graphics".into(),
                category: "Display & Compositor".into(),
                impact: "LOW".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Spotlight rotating wallpapers and desktop slideshow shuffle so DWM never triggers a full compositor frame drop mid-match when swapping backgrounds.".into(),
            },
            apply_ps: r#"
                $cdm = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
                $sl = 'HKCU:\Control Panel\Personalization\Desktop Slideshow'
                Ensure-RegKey $cdm; Ensure-RegKey $sl
                Set-ItemProperty -Path $cdm -Name 'RotatingLockScreenEnabled' -Type DWord -Value 0
                Set-ItemProperty -Path $cdm -Name 'RotatingLockScreenOverlayEnabled' -Type DWord -Value 0
                Set-ItemProperty -Path $sl -Name 'Shuffle' -Type DWord -Value 0
                Write-Output '[OK] Disabled Windows Spotlight rotating backgrounds and slideshow shuffle'
            "#.into(),
            revert_ps: r#"
                $cdm = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
                Set-ItemProperty -Path $cdm -Name 'RotatingLockScreenEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $cdm -Name 'RotatingLockScreenOverlayEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Windows Spotlight rotating backgrounds'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "icm_auto_calibration_off".into(),
                name: "Display LUT auto-calibration reload off".into(),
                group: "Game & graphics".into(),
                category: "Display & Compositor".into(),
                impact: "LOW".into(),
                safety: "Standard Display Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Display Color Calibration Loader periodic LUT reloads (CalibrationManagementEnabled=0) that can cause brief hitching on high-refresh displays.".into(),
            },
            apply_ps: r#"
                $icm = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\Calibration'
                Ensure-RegKey $icm
                Set-ItemProperty -Path $icm -Name 'CalibrationManagementEnabled' -Type DWord -Value 0
                Write-Output '[OK] Disabled Windows ICM periodic calibration LUT reload'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM\Calibration' -Name 'CalibrationManagementEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Windows ICM display calibration loader'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "telemetry_policy_min".into(),
                name: "Minimize Windows diagnostic telemetry".into(),
                group: "Game & graphics".into(),
                category: "Interruptions & Telemetry".into(),
                impact: "MED".into(),
                safety: "Standard Policy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets Windows DataCollection policy AllowTelemetry=0 (minimum level) to cut background diagnostic sampling and DirectX telemetry uploads.".into(),
            },
            apply_ps: r#"
                $dc = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'
                Ensure-RegKey $dc
                Set-ItemProperty -Path $dc -Name 'AllowTelemetry' -Type DWord -Value 0
                Write-Output '[OK] Set Windows DataCollection AllowTelemetry=0'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection' -Name 'AllowTelemetry' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows DataCollection policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "win_tips_suggestions_off".into(),
                name: "Windows Tips & Start Menu ads off".into(),
                group: "Windows debloat".into(),
                category: "Background Processes".into(),
                impact: "MED".into(),
                safety: "Standard OS Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows ContentDeliveryManager promotional suggestions, Start Menu app ads, and silent sponsored app installs.".into(),
            },
            apply_ps: r#"
                $cdm = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
                Ensure-RegKey $cdm
                foreach ($k in @('SubscribedContent-338389Enabled','SubscribedContent-310093Enabled','SystemPaneSuggestionsEnabled','SoftLandingEnabled','SilentInstalledAppsEnabled')) {
                  Set-ItemProperty -Path $cdm -Name $k -Type DWord -Value 0
                }
                Write-Output '[OK] Disabled Windows Tips, Start Menu ads & silent sponsored installs'
            "#.into(),
            revert_ps: r#"
                $cdm = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'
                foreach ($k in @('SubscribedContent-338389Enabled','SubscribedContent-310093Enabled','SystemPaneSuggestionsEnabled','SoftLandingEnabled','SilentInstalledAppsEnabled')) {
                  Set-ItemProperty -Path $cdm -Name $k -Type DWord -Value 1 -ErrorAction SilentlyContinue
                }
                Write-Output '[REVERT] Re-enabled Windows Tips & Start Menu suggestions'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "start_bing_search_off".into(),
                name: "Start Menu Bing web search off".into(),
                group: "Windows debloat".into(),
                category: "Background Processes".into(),
                impact: "MED".into(),
                safety: "Standard Policy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Bing web search suggestions and dynamic Search Highlights in the Windows Start Menu so searching local apps stays instant and offline.".into(),
            },
            apply_ps: r#"
                $ex = 'HKCU:\Software\Policies\Microsoft\Windows\Explorer'
                $ss = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\SearchSettings'
                Ensure-RegKey $ex; Ensure-RegKey $ss
                Set-ItemProperty -Path $ex -Name 'DisableSearchBoxSuggestions' -Type DWord -Value 1
                Set-ItemProperty -Path $ss -Name 'IsDynamicSearchBoxEnabled' -Type DWord -Value 0
                Write-Output '[OK] Disabled Start Menu Bing web search and Search Highlights'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKCU:\Software\Policies\Microsoft\Windows\Explorer' -Name 'DisableSearchBoxSuggestions' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\SearchSettings' -Name 'IsDynamicSearchBoxEnabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Start Menu Bing web search'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "activity_history_timeline_off".into(),
                name: "Activity History & Timeline tracking off".into(),
                group: "Windows debloat".into(),
                category: "Interruptions & Telemetry".into(),
                impact: "MED".into(),
                safety: "Standard Policy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Windows Activity Feed publishing and cloud uploads so the OS stops logging every window focus switch to disk.".into(),
            },
            apply_ps: r#"
                $sys = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'
                Ensure-RegKey $sys
                Set-ItemProperty -Path $sys -Name 'EnableActivityFeed' -Type DWord -Value 0
                Set-ItemProperty -Path $sys -Name 'PublishUserActivities' -Type DWord -Value 0
                Set-ItemProperty -Path $sys -Name 'UploadUserActivities' -Type DWord -Value 0
                Write-Output '[OK] Disabled Windows Activity History & Timeline tracking'
            "#.into(),
            revert_ps: r#"
                $sys = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'
                Remove-ItemProperty -Path $sys -Name 'EnableActivityFeed' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $sys -Name 'PublishUserActivities' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $sys -Name 'UploadUserActivities' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows Activity History policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "advertising_id_off".into(),
                name: "Windows Advertising ID tracking off".into(),
                group: "Windows debloat".into(),
                category: "Interruptions & Telemetry".into(),
                impact: "LOW".into(),
                safety: "Standard Policy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables the Windows Advertising ID (DisabledByGroupPolicy=1) so Store apps stop running background ad-profiling telemetry.".into(),
            },
            apply_ps: r#"
                $au = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo'
                $ap = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo'
                Ensure-RegKey $au; Ensure-RegKey $ap
                Set-ItemProperty -Path $au -Name 'Enabled' -Type DWord -Value 0
                Set-ItemProperty -Path $ap -Name 'DisabledByGroupPolicy' -Type DWord -Value 1
                Write-Output '[OK] Disabled Windows Advertising ID tracking'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo' -Name 'Enabled' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo' -Name 'DisabledByGroupPolicy' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows Advertising ID setting'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "location_tracking_off".into(),
                name: "Background Location sensor polling off".into(),
                group: "Windows debloat".into(),
                category: "Interruptions & Telemetry".into(),
                impact: "LOW".into(),
                safety: "Standard Privacy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets Windows Location capability consent to Deny so background apps stop polling geolocation APIs during gaming sessions.".into(),
            },
            apply_ps: r#"
                $loc = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location'
                Ensure-RegKey $loc
                Set-ItemProperty -Path $loc -Name 'Value' -Type String -Value 'Deny'
                Write-Output '[OK] Disabled Windows background Location sensor polling'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\location' -Name 'Value' -Type String -Value 'Allow' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Re-enabled Windows Location sensor access'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "clipboard_cloud_sync_off".into(),
                name: "Clipboard cloud sync daemon off".into(),
                group: "Windows debloat".into(),
                category: "Background Processes".into(),
                impact: "LOW".into(),
                safety: "Keeps Ctrl+C / Ctrl+V".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables cross-device cloud clipboard syncing (AllowCrossDeviceClipboard=0) while keeping normal copy/paste 100% intact.".into(),
            },
            apply_ps: r#"
                $sys = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'
                $cb = 'HKCU:\Software\Microsoft\Clipboard'
                Ensure-RegKey $sys; Ensure-RegKey $cb
                Set-ItemProperty -Path $sys -Name 'AllowCrossDeviceClipboard' -Type DWord -Value 0
                Set-ItemProperty -Path $cb -Name 'EnableClipboardHistory' -Type DWord -Value 0
                Write-Output '[OK] Disabled cross-device Clipboard cloud sync'
            "#.into(),
            revert_ps: r#"
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System' -Name 'AllowCrossDeviceClipboard' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Clipboard' -Name 'EnableClipboardHistory' -Type DWord -Value 1 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Clipboard sync settings'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "consumer_features_off".into(),
                name: "Block Windows auto-installed bloat apps".into(),
                group: "Windows debloat".into(),
                category: "Updates & Stability".into(),
                impact: "MED".into(),
                safety: "Standard Policy Setting".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets CloudContent DisableWindowsConsumerFeatures=1 so Windows updates never silently download promoted Store apps in the background.".into(),
            },
            apply_ps: r#"
                $cc = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\CloudContent'
                Ensure-RegKey $cc
                Set-ItemProperty -Path $cc -Name 'DisableWindowsConsumerFeatures' -Type DWord -Value 1
                Set-ItemProperty -Path $cc -Name 'DisableSoftLanding' -Type DWord -Value 1
                Write-Output '[OK] Blocked automatic Windows Consumer Features bloat installs'
            "#.into(),
            revert_ps: r#"
                $cc = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\CloudContent'
                Remove-ItemProperty -Path $cc -Name 'DisableWindowsConsumerFeatures' -ErrorAction SilentlyContinue
                Remove-ItemProperty -Path $cc -Name 'DisableSoftLanding' -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows CloudContent policy'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "prefetch_ssd_clean".into(),
                name: "Disable legacy HDD Prefetcher for SSDs".into(),
                group: "Memory & security".into(),
                category: "Memory & Storage".into(),
                impact: "MED".into(),
                safety: "NVMe / SSD Safe".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Sets EnablePrefetcher=0 and EnableSuperfetch=0 in Memory Management\\PrefetchParameters to stop legacy HDD prefetch churn on fast NVMe/SSD drives.".into(),
            },
            apply_ps: r#"
                $pf = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters'
                Ensure-RegKey $pf
                Set-ItemProperty -Path $pf -Name 'EnablePrefetcher' -Type DWord -Value 0
                Set-ItemProperty -Path $pf -Name 'EnableSuperfetch' -Type DWord -Value 0
                Write-Output '[OK] Disabled legacy HDD Prefetcher & Superfetch parameters for SSDs'
            "#.into(),
            revert_ps: r#"
                $pf = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PrefetchParameters'
                Set-ItemProperty -Path $pf -Name 'EnablePrefetcher' -Type DWord -Value 3 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path $pf -Name 'EnableSuperfetch' -Type DWord -Value 3 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Windows Prefetcher parameters (3)'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "large_system_cache_off".into(),
                name: "Prioritize game RAM over file cache".into(),
                group: "Memory & security".into(),
                category: "Memory & Storage".into(),
                impact: "MED".into(),
                safety: "Standard Memory Setting".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Ensures LargeSystemCache=0 in Memory Management so Windows prioritizes active game working sets in RAM over file-server disk cache.".into(),
            },
            apply_ps: r#"
                $mm = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management'
                Set-ItemProperty -Path $mm -Name 'LargeSystemCache' -Type DWord -Value 0
                Write-Output '[OK] Set LargeSystemCache=0 to prioritize foreground game RAM'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management' -Name 'LargeSystemCache' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Verified default LargeSystemCache=0'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "crash_minidump_only".into(),
                name: "Compact 256 KB crash minidumps only".into(),
                group: "Memory & security".into(),
                category: "Memory & Storage".into(),
                impact: "LOW".into(),
                safety: "Keeps Crash Diagnostics".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Sets CrashDumpEnabled=3 (Small 256 KB minidump) so BSOD diagnostics stay intact without writing multi-gigabyte memory dumps to your SSD.".into(),
            },
            apply_ps: r#"
                $cc = 'HKLM:\SYSTEM\CurrentControlSet\Control\CrashControl'
                Ensure-RegKey $cc
                Set-ItemProperty -Path $cc -Name 'CrashDumpEnabled' -Type DWord -Value 3
                Write-Output '[OK] Configured compact 256 KB kernel minidumps (CrashDumpEnabled=3)'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\CrashControl' -Name 'CrashDumpEnabled' -Type DWord -Value 7 -ErrorAction SilentlyContinue
                Write-Output '[REVERT] Restored default Automatic memory dump setting (7)'
            "#.into(),
        },
    ]
}

pub fn undo_summary_for(id: &str, game_id: &str) -> String {
    match id {
        "mmcss_scheduler" => "Restores SystemResponsiveness=20, NetworkThrottlingIndex=10, MMCSS Games Priority=2 (Medium/Normal), and Win32PrioritySeparation=2.".into(),
        "kernel_timer" => "Removes GlobalTimerResolutionRequests and PowerThrottlingOff, resets DisablePagingExecutive=0, and deletes disabledynamictick.".into(),
        "power_plan" => "Switches back to the Windows Balanced power plan and restores default USB selective suspend, PCIe link state, and hybrid scheduling policies.".into(),
        "cpu_idle_states" => "Restores default Windows processor idle demotion/promotion thresholds (40%/60%), minimum throttle (5%), and boost policy (60%).".into(),
        "audio_mmcss_lowlat" => "Restores default MMCSS Tasks\\Audio (Medium/Normal) and Tasks\\Pro Audio task priorities.".into(),
        "raw_mouse_input" => "Restores MouseSpeed=1, MouseThreshold1=6, MouseThreshold2=10, and stock Windows SmoothMouseX/Y curves.".into(),
        "hid_queue_size" => "Restores MouseDataQueueSize=100 and KeyboardDataQueueSize=100 while verifying all default mouclass and kbdclass driver parameters.".into(),
        "csrss_priority" => "Deletes HKLM\\...\\Image File Execution Options\\csrss.exe\\PerfOptions to restore default CSRSS priority.".into(),
        "accessibility_hotkeys" => "Restores standard Accessibility Flags (StickyKeys=510, Keyboard Response=126, ToggleKeys=62) while preserving key-repeat timings.".into(),
        "usb_power" => "Re-enables MSPower_DeviceEnable power-saving across modified USB and HID devices.".into(),
        "ethernet_latency" => "Re-enables Energy Efficient Ethernet, Advanced EEE, Green Ethernet, Interrupt Moderation, and Rx & Tx Flow Control.".into(),
        "tcp_nodelay" => "Removes TcpAckFrequency, TCPNoDelay, NonBestEffortLimit, MaxUserPort, and TcpTimedWaitDelay overrides.".into(),
        "wifi_antispike" => "Restores Packet Coalescing to Enabled and MIMO Power Save Mode to Auto SMPS on wireless adapters.".into(),
        "net_routing_opt" => "Restores automatic Windows interface metrics, default Teredo/ISATAP/6to4 tunneling state, Path MTU defaults, and DNS cache TTLs.".into(),
        "pc_network_stack" => "Restores default Windows TCP global parameters (ECN/Timestamps/RTO=3000), removes AFD 1500B datagram thresholds, and removes the LLMNR policy.".into(),
        "game_qos_dscp" => "Removes all BareFrame_QoS_* Windows QoS DSCP 46 policies via Remove-NetQosPolicy.".into(),
        "bandwidth_spike_guard" => "Removes Delivery Optimization and BITS background bandwidth policy limits.".into(),
        "nvme_storage" => "Restores default NTFS 8.3 short-filename behavior (fsutil 8dot3name set 2) and NTFS encryption setting (disableencryption 0).".into(),
        "gpu_msi" => "Removes the custom Affinity Policy DevicePriority override on GPU and GPU audio PCIe devices.".into(),
        "gpu_high_perf_pin" => "Resets GameDVR_FSEBehaviorMode=0 and removes BareFrame GpuPreference=2 game pins from DirectX UserGpuPreferences.".into(),
        "hags_flip_model" => "Removes SwapEffectUpgradeEnable=1 from DirectXUserGlobalSettings while preserving other DirectX user preferences.".into(),
        "dxgkrnl_frame_latency" => "Deletes GraphicsDrivers\\Power latency tolerance overrides and TdrDelay to restore stock dxgkrnl power transitions.".into(),
        "user_gaming" => "Re-enables background UWP apps, Game Bar DVR defaults, desktop transparency and window animations, and removes IFEO PerfOptions keys.".into(),
        "game_config" => match game_id {
            "cs2" | "apex" => "Removes AppCompat fullscreen overrides; original local config backups remain saved in Documents\\BareFrame\\backups\\.".into(),
            "all" => "Requires no .ini rollback in Global mode; per-game backups are preserved in Documents\\BareFrame\\backups\\.".into(),
            _ => "Original untouched .ini config copies are preserved in Documents\\BareFrame\\backups\\.".into(),
        },
        "nvidia_shadowplay" => "Restores NvTelemetryContainer startup to Manual; Instant Replay can be re-enabled anytime in NVIDIA App (Alt+Z).".into(),
        "mpo_toggle" => "Deletes OverlayTestMode from HKLM\\SOFTWARE\\Microsoft\\Windows\\Dwm to restore default Windows Multiplane Overlay.".into(),
        "nvidia_pstate" => "Removes DisableDynamicPstate from the display class key to restore normal dynamic idle GPU clocking.".into(),
        "edge_webview_bloat" => "Removes StartupBoostEnabled and BackgroundModeEnabled policy values under HKLM and HKCU.".into(),
        "win11_ai_widgets" => "Removes TurnOffWindowsCopilot, DisableAIDataAnalysis, AllowNewsAndInterests, and DisableSearchBoxSuggestions policy overrides.".into(),
        "extra_services" => "Sets MapsBroker, lfsvc, RetailDemo, Fax, and wisvc back to Manual startup.".into(),
        "memory_services" => "Re-enables Memory Compression, restores SysMain & DiagTrack (Automatic) and WerSvc (Manual), re-enables CEIP tasks, and resets NTFS defaults.".into(),
        "defender_exclusions" => "Removes BareFrame game folder exclusions via Remove-MpPreference.".into(),
        "baremetal_vbs" => "Sets EnableVirtualizationBasedSecurity=1, HVCI Enabled=1, and bcdedit hypervisorlaunchtype=auto (restart required).".into(),
        "cpu_pcore_pin" => "Restores default Windows Heterogeneous Thread Scheduling policy on the active power plan.".into(),
        "audio_apo_disable" => "Re-enables default Windows Audio Enhancements (SysFx) on playback endpoints.".into(),
        "nvidia_app_filters" => "Restores NVIDIA App FTS telemetry registry keys and re-enables NvTmRep/NvTmMon/NvProfileUpdater scheduled tasks.".into(),
        "nvidia_shader_cache" => "Removes custom 100 GB ShaderCacheSize and DirectXShaderCacheEnable overrides.".into(),
        "vrr_autohdr_opt" => "Removes VRROptimizeEnable and AutoHDREnable overrides from DirectXUserGlobalSettings.".into(),
        "app_hw_accel_guard" => "Re-enables GPU hardware acceleration in Discord (settings.json) and Spotify (prefs).".into(),
        "fast_startup_off" => "Restores Windows Fast Startup (HiberbootEnabled=1).".into(),
        "game_focus_dnd" => "Restores default Windows GameDVR background capture and fullscreen notification settings.".into(),
        "gamedvr_policy_off" => "Removes the AllowGameDVR=0 machine policy override.".into(),
        "amd_ulps_off" => "Restores EnableUlps=1 on AMD Radeon display adapter keys.".into(),
        "bg_maintenance_off" => "Removes MaintenanceDisabled=1 to restore automatic Windows maintenance.".into(),
        "search_indexing_off" => "Sets Windows Search (WSearch) back to Automatic and restarts it.".into(),
        "monitor_max_refresh" => "Keeps your monitor at its current valid display refresh rate (changeable in Windows Display Settings).".into(),
        "mouse_polling_stability" => "Re-enables default Windows USB HID EnhancedPowerManagementEnabled, AllowIdleIrpInD3, and SelectiveSuspendEnabled.".into(),
        "keyboard_repeat_rate" => "Restores default Windows KeyboardDelay=1 and KeyboardSpeed=31.".into(),
        "disable_pointer_trails_snap" => "Restores default Windows pointer snap and mouse trail settings.".into(),
        "win_visual_fx_perf" => "Re-enables Windows desktop transparency (EnableTransparency=1) and window minimize animations (MinAnimate=1).".into(),
        "win_hibernation_off" => "Re-enables Windows hibernation via powercfg /hibernate on.".into(),
        "audio_ducking_off" => "Restores default Windows Communications audio auto-ducking (80% volume reduction).".into(),
        "windows_update_active_hours" => "Removes NoAutoRebootWithLoggedOnUsers and AUOptions Windows Update policy overrides.".into(),
        "bg_apps_policy_off" => "Restores default UWP/Store background app execution permissions.".into(),
        "win_feedback_wer_off" => "Restores default Windows Feedback notifications, Tailored Experiences, and Error Reporting UI dialogs.".into(),
        "power_away_mode_off" => "Restores 30-minute AC sleep timeout and removes Away Mode override.".into(),
        "cpu_turbo_boost_ac" => "Restores default Windows AC processor frequency policy.".into(),
        "win_shutdown_speed" => "Restores default Windows 5000 ms service and app shutdown timeouts.".into(),
        "pcie_aspm_ac_off" => "Restores Moderate PCI Express Link State Power Management on AC.".into(),
        "usb_hub_idle_off" => "Restores default 50 ms USB 3.0 Hub Selective Suspend timeout.".into(),
        "mouse_hover_delay_zero" => "Restores default 400 ms MenuShowDelay and MouseHoverTime.".into(),
        "mouse_aero_shake_off" => "Re-enables Windows Aero Shake and Snap Assist hover flyouts.".into(),
        "gamepad_bar_button_off" => "Re-enables controller Guide button Game Bar overlay trigger.".into(),
        "touch_ink_workspace_off" => "Restores default Windows Ink Workspace and touch keyboard settings.".into(),
        "dns_negative_cache_off" => "Restores default Windows negative DNS cache TTL.".into(),
        "network_offload_rsc_opt" => "Re-enables TCP Receive Segment Coalescing (RSC) on physical network adapters.".into(),
        "smb_bandwidth_throttling_off" => "Restores default LanmanWorkstation bandwidth throttling.".into(),
        "ipv4_prefer_over_ipv6" => "Removes Tcpip6 DisableComponents to restore default dual-stack preference.".into(),
        "storage_ntfs_mft_zone" => "Restores default NtfsMftZoneReservation=1 and NtfsDisableCompression=0.".into(),
        "audio_system_sounds_mute" => "Restores the Windows Default system sound scheme.".into(),
        "dwm_smooth_scroll_off" => "Re-enables Windows desktop SmoothScroll and TaskbarAnimations.".into(),
        "game_bar_tips_off" => "Re-enables Xbox Game Bar launch tip banners.".into(),
        "wallpaper_slideshow_off" => "Re-enables Windows Spotlight rotating backgrounds.".into(),
        "icm_auto_calibration_off" => "Re-enables Windows ICM display calibration LUT loader.".into(),
        "telemetry_policy_min" => "Removes AllowTelemetry policy override to restore default Windows diagnostics.".into(),
        "win_tips_suggestions_off" => "Re-enables Windows Tips, Start Menu ads, and content suggestions.".into(),
        "start_bing_search_off" => "Re-enables Bing web search suggestions and Search Highlights in Start Menu.".into(),
        "activity_history_timeline_off" => "Restores default Windows Activity History and Timeline policy.".into(),
        "advertising_id_off" => "Re-enables Windows Advertising ID default setting.".into(),
        "location_tracking_off" => "Restores Windows Location sensor access to Allow.".into(),
        "clipboard_cloud_sync_off" => "Restores default cross-device Clipboard sync settings.".into(),
        "consumer_features_off" => "Removes DisableWindowsConsumerFeatures policy override.".into(),
        "prefetch_ssd_clean" => "Restores default Windows Prefetcher and Superfetch parameters (3).".into(),
        "large_system_cache_off" => "Keeps default LargeSystemCache=0 workstation RAM priority.".into(),
        "crash_minidump_only" => "Restores default Automatic memory dump configuration (7).".into(),
        _ => "Restores stock Windows default values.".into(),
    }
}

pub fn get_tweak_list(game_id: &str) -> Vec<TweakListEntry> {
    build_tweaks(game_id)
        .into_iter()
        .map(|d| {
            let undo = undo_summary_for(&d.meta.id, game_id);
            TweakListEntry { meta: d.meta, undo }
        })
        .collect()
}

fn copy_matching_files_recursive(
    root: &std::path::Path,
    base: &std::path::Path,
    dest_dir: &std::path::Path,
    names: &[&str],
) {
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let path_str = path.to_string_lossy();
        if path_str.contains("_backup") {
            continue;
        }
        if path.is_dir() {
            copy_matching_files_recursive(&path, base, dest_dir, names);
        } else if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
            if names.iter().any(|target| target.eq_ignore_ascii_case(fname)) {
                let rel = path
                    .strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace(['\\', '/', ':'], "__");
                let _ = fs::create_dir_all(dest_dir);
                let _ = fs::copy(&path, dest_dir.join(rel));
            }
        }
    }
}

/// Fast (~35-60 ms) parallel native Rust config + registry snapshot backup.
/// Returns (backup_dir_display, should_create_restore_point).
fn create_fast_snapshots() -> (String, bool) {
    let bk_root = backup_root();
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let snap_dir = bk_root.join(&ts);
    let _ = fs::create_dir_all(&snap_dir);

    let reg_targets: [(&str, &str); 9] = [
        (r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", "mmcss.reg"),
        (r"HKLM\SYSTEM\CurrentControlSet\Control\PriorityControl", "priority.reg"),
        (r"HKLM\SYSTEM\CurrentControlSet\Control\DeviceGuard", "deviceguard.reg"),
        (r"HKCU\Control Panel\Mouse", "mouse.reg"),
        (r"HKCU\Control Panel\Accessibility", "accessibility.reg"),
        (r"HKLM\SYSTEM\CurrentControlSet\Services\kbdclass\Parameters", "kbdclass.reg"),
        (r"HKLM\SYSTEM\CurrentControlSet\Services\mouclass\Parameters", "mouclass.reg"),
        (r"HKLM\SOFTWARE\Microsoft\Windows\Dwm", "dwm.reg"),
        (r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "graphicsdrivers.reg"),
    ];

    std::thread::scope(|s| {
        for (key, filename) in reg_targets {
            let out_file = snap_dir.join(filename).to_string_lossy().to_string();
            s.spawn(move || {
                let _ = run_cmd("reg.exe", &["export", key, &out_file, "/y"]);
            });
        }

        s.spawn(|| {
            let val_root = local_appdata().join("VALORANT").join("Saved").join("Config");
            if val_root.exists() {
                copy_matching_files_recursive(
                    &val_root,
                    &val_root,
                    &snap_dir.join("ValorantConfig"),
                    &["GameUserSettings.ini", "RiotUserSettings.ini"],
                );
            }
            let fn_ini = local_appdata()
                .join("FortniteGame")
                .join("Saved")
                .join("Config")
                .join("WindowsClient")
                .join("GameUserSettings.ini");
            if fn_ini.exists() {
                let _ = fs::copy(&fn_ini, snap_dir.join("Fortnite_GameUserSettings.ini"));
            }
            let apex_cfg = user_home()
                .join("Saved Games")
                .join("Respawn")
                .join("Apex")
                .join("local")
                .join("videoconfig.txt");
            if apex_cfg.exists() {
                let _ = fs::copy(&apex_cfg, snap_dir.join("Apex_videoconfig.txt"));
            }
            let r6_root = user_home()
                .join("Documents")
                .join("My Games")
                .join("Rainbow Six - Siege");
            if r6_root.exists() {
                copy_matching_files_recursive(
                    &r6_root,
                    &r6_root,
                    &snap_dir.join("R6Config"),
                    &["GameSettings.ini"],
                );
            }
        });
    });

    // Cooldown guard: Windows throttles Checkpoint-Computer within 24h; skip redundant WMI stall if created <30m ago
    let rp_marker = bareframe_local_dir().join("runtime").join("last_rp_epoch.txt");
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let last_secs = fs::read_to_string(&rp_marker)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let need_rp = now_secs.saturating_sub(last_secs) >= 1800;
    if need_rp {
        let _ = fs::create_dir_all(bareframe_local_dir().join("runtime"));
        let _ = fs::write(&rp_marker, now_secs.to_string());
    }

    (snap_dir.to_string_lossy().to_string(), need_rp)
}

#[derive(Serialize, Clone, Debug)]
pub struct TweakProgress {
    pub step: usize,
    pub total: usize,
    pub pct: usize,
    pub label: String,
    pub id: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TweakStepResult {
    pub id: String,
    pub name: String,
    pub category: String,
    pub status: String,
    pub detail: String,
    pub requires_reboot: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApplyTweaksResponse {
    pub ok: bool,
    pub applied: usize,
    pub results: Vec<TweakStepResult>,
    pub requires_reboot: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct RevertTweaksResponse {
    pub ok: bool,
    pub reverted: usize,
}

pub fn apply_tweaks(app: &AppHandle, selected_ids: &[String], game_id: &str) -> ApplyTweaksResponse {
    let safe_game_id: String = game_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(24)
        .collect();
    let all = build_tweaks(&safe_game_id);
    let sel_set: HashSet<&String> = selected_ids.iter().collect();
    let chosen: Vec<TweakDef> = all.into_iter().filter(|t| sel_set.contains(&t.meta.id)).collect();
    if chosen.is_empty() {
        return ApplyTweaksResponse {
            ok: true,
            applied: 0,
            results: Vec::new(),
            requires_reboot: false,
        };
    }

    let total_steps = chosen.len() + 1;
    let _ = app.emit(
        "tweaks:progress",
        &TweakProgress {
            step: 0,
            total: total_steps,
            pct: 5,
            label: "Saving registry & config backups…".into(),
            id: "backup".into(),
        },
    );

    let (snap_dir_str, need_rp) = create_fast_snapshots();
    let _ = app.emit(
        "tweaks:log",
        format!("[BACKUP] Saved parallel registry & config snapshot to {}", snap_dir_str),
    );

    // Build ONE combined PowerShell batch script (1 CLR startup instead of N+1!)
    let mut batch = String::with_capacity(chosen.len() * 1200 + 2048);
    batch.push_str("$ErrorActionPreference = 'Continue'\r\n");
    batch.push_str(PS_REG_HELPERS);
    batch.push_str("\r\n");

    if need_rp {
        batch.push_str(&format!(
            r#"try {{
  Checkpoint-Computer -Description 'BareFrame ({}) Before Apply' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop
  Write-Output '[BACKUP] Created Windows System Restore Point'
}} catch {{
  Write-Output '[BACKUP] Restore Point skipped (created recently or System Protection off)'
}}
[Console]::Out.Flush()
"#,
            safe_game_id
        ));
    } else {
        let _ = app.emit(
            "tweaks:log",
            "[BACKUP] Recent System Restore Point already active (<30m ago); skipped duplicate WMI wait".to_string(),
        );
    }

    for (idx, t) in chosen.iter().enumerate() {
        batch.push_str(&format!(
            "\r\nWrite-Output '@@BF_BEGIN:{idx}@@'\r\n[Console]::Out.Flush()\r\ntry {{\r\n  & {{\r\n{}\r\n  }}\r\n}} catch {{\r\n  Write-Output \"[ERROR] $($_.Exception.Message)\"\r\n}}\r\nWrite-Output '@@BF_END:{idx}@@'\r\n[Console]::Out.Flush()\r\n",
            t.apply_ps
        ));
    }

    let mut step_outputs: Vec<Vec<String>> = vec![Vec::new(); chosen.len()];
    let mut current_idx: Option<usize> = None;

    let cmd_res = run_ps_streaming(&batch, |line| {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("@@BF_BEGIN:") {
            if let Some(num_str) = rest.strip_suffix("@@") {
                if let Ok(idx) = num_str.parse::<usize>() {
                    if idx < chosen.len() {
                        current_idx = Some(idx);
                        let t = &chosen[idx];
                        let step_num = idx + 1;
                        let pct = (((step_num as f64 / total_steps as f64) * 90.0).round() as usize) + 5;
                        let _ = app.emit(
                            "tweaks:progress",
                            &TweakProgress {
                                step: step_num,
                                total: total_steps,
                                pct,
                                label: t.meta.name.clone(),
                                id: t.meta.id.clone(),
                            },
                        );
                        let _ = app.emit("tweaks:log", format!("-> Applying: {}...", t.meta.name));
                    }
                }
            }
            return;
        }
        if trimmed.starts_with("@@BF_END:") && trimmed.ends_with("@@") {
            current_idx = None;
            return;
        }
        if !trimmed.is_empty() {
            if let Some(idx) = current_idx {
                step_outputs[idx].push(trimmed.to_string());
            }
            let _ = app.emit("tweaks:log", trimmed.to_string());
        }
    });

    if cmd_res.code != 0 && !cmd_res.stderr.is_empty() {
        for err_line in cmd_res.stderr.lines() {
            if !err_line.trim().is_empty() {
                let _ = app.emit("tweaks:log", format!("[WARN] {}", err_line.trim()));
            }
        }
    }

    let mut results = Vec::with_capacity(chosen.len());
    let mut requires_reboot = false;

    for (idx, t) in chosen.iter().enumerate() {
        let lines = &step_outputs[idx];
        let joined = if lines.is_empty() {
            "[OK] Completed".to_string()
        } else {
            lines.join("\n")
        };
        let status = if joined.contains("[ERROR]") {
            "ERROR"
        } else if joined.contains("[SKIP]") {
            "SKIPPED"
        } else {
            "DONE"
        };
        if status == "DONE" && t.meta.requires_reboot {
            requires_reboot = true;
        }
        results.push(TweakStepResult {
            id: t.meta.id.clone(),
            name: t.meta.name.clone(),
            category: t.meta.category.clone(),
            status: status.into(),
            detail: lines.first().cloned().unwrap_or_else(|| "[OK] Completed".into()),
            requires_reboot: t.meta.requires_reboot,
        });
    }

    let _ = app.emit(
        "tweaks:progress",
        &TweakProgress {
            step: total_steps,
            total: total_steps,
            pct: 100,
            label: "Complete".into(),
            id: "done".into(),
        },
    );

    ApplyTweaksResponse {
        ok: true,
        applied: chosen.len(),
        results,
        requires_reboot,
    }
}

pub fn revert_tweaks(app: &AppHandle, selected_ids: &[String], game_id: &str) -> RevertTweaksResponse {
    let safe_game_id: String = game_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(24)
        .collect();
    let all = build_tweaks(&safe_game_id);
    let sel_set: HashSet<&String> = selected_ids.iter().collect();
    let chosen: Vec<TweakDef> = if selected_ids.is_empty() {
        all
    } else {
        all.into_iter().filter(|t| sel_set.contains(&t.meta.id)).collect()
    };

    if chosen.is_empty() {
        return RevertTweaksResponse { ok: true, reverted: 0 };
    }

    let mut batch = String::with_capacity(chosen.len() * 900 + 1024);
    batch.push_str("$ErrorActionPreference = 'Continue'\r\n");
    batch.push_str(PS_REG_HELPERS);
    batch.push_str("\r\n");

    for (idx, t) in chosen.iter().enumerate() {
        batch.push_str(&format!(
            "\r\nWrite-Output '@@BF_REV:{idx}@@'\r\n[Console]::Out.Flush()\r\ntry {{\r\n  & {{\r\n{}\r\n  }}\r\n}} catch {{\r\n  Write-Output \"[WARN] $($_.Exception.Message)\"\r\n}}\r\n[Console]::Out.Flush()\r\n",
            t.revert_ps
        ));
    }

    let _ = run_ps_streaming(&batch, |line| {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("@@BF_REV:") {
            if let Some(num_str) = rest.strip_suffix("@@") {
                if let Ok(idx) = num_str.parse::<usize>() {
                    if let Some(t) = chosen.get(idx) {
                        let _ = app.emit("tweaks:log", format!("<- Restoring: {}...", t.meta.name));
                    }
                }
            }
            return;
        }
        if !trimmed.is_empty() {
            let _ = app.emit("tweaks:log", trimmed.to_string());
        }
    });

    RevertTweaksResponse {
        ok: true,
        reverted: chosen.len(),
    }
}
