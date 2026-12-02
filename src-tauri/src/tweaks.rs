use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use tauri::{AppHandle, Emitter};
use crate::games::{get_game_profile, GameProfile};
use crate::util::{backup_root, run_ps};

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
        safety: format!("{} Safe", profile.anti_cheat),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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

        // ==================== 2. INPUT & USB (4) ====================
        TweakDef {
            meta: TweakMeta {
                id: "raw_mouse_input".into(),
                name: "1:1 linear mouse response".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "HIGH".into(),
                safety: "Anti-Cheat Safe".into(),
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
                name: "Mouse & keyboard input queue".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "HIGH".into(),
                safety: "4K/8K Hz Safe".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Tightens mouclass MouseDataQueueSize and kbdclass KeyboardDataQueueSize from 100 down to 32 packets while preserving all Windows HID class driver parameters — reducing input buffer latency while staying drop-free on 1000–8000 Hz peripherals.".into(),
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
                Set-ItemProperty -Path $mp -Name 'MouseDataQueueSize' -Type DWord -Value 32
                Set-ItemProperty -Path $kp -Name 'KeyboardDataQueueSize' -Type DWord -Value 32
                Write-Output '[OK] Set MouseDataQueueSize=32 & KeyboardDataQueueSize=32 (driver parameters preserved)'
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
                id: "accessibility_hotkeys".into(),
                name: "Sticky & Filter key popups off".into(),
                group: "Input & USB".into(),
                category: "Input & Peripherals".into(),
                impact: "MED".into(),
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                id: "nvme_storage".into(),
                name: "NVMe MSI-X & NTFS low-latency I/O".into(),
                group: "Hardware & network".into(),
                category: "Network & Storage".into(),
                impact: "MED".into(),
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                id: "hags_flip_model".into(),
                name: "Hardware GPU scheduling & Flip Model".into(),
                group: "Game & graphics".into(),
                category: "Graphics & Display".into(),
                impact: "HIGH".into(),
                safety: "Anti-Cheat Safe".into(),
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
                id: "user_gaming".into(),
                name: format!("Game Mode & CPU/I/O priority ({})", profile.short_name),
                group: "Game & graphics".into(),
                category: format!("Program · {}", profile.short_name),
                impact: "MED".into(),
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                safety: "Anti-Cheat Safe".into(),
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
                impact: "VERY HIGH".into(),
                safety: "Optional: Disables WSL2/Hyper-V".into(),
                requires_reboot: true,
                opt_in: true,
                description: format!(
                    "Disables Windows Virtualization-Based Security (VBS), Memory Integrity (HVCI), and Hyper-V launch (+10–18% CPU FPS). {}",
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
    ]
}

pub fn get_tweak_list(game_id: &str) -> Vec<TweakMeta> {
    build_tweaks(game_id).into_iter().map(|d| d.meta).collect()
}

fn create_backup(app: &AppHandle, game_id: &str) {
    let bk_root = backup_root();
    let _ = fs::create_dir_all(&bk_root);
    let root_escaped = bk_root.to_string_lossy().replace('\\', "\\\\");
    let script = format!(
        r#"
        $ts = Get-Date -Format 'yyyyMMdd-HHmmss'
        $dir = Join-Path "{root_escaped}" $ts
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        & reg.exe export 'HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile' (Join-Path $dir 'mmcss.reg') /y 2>$null | Out-Null
        & reg.exe export 'HKLM\SYSTEM\CurrentControlSet\Control\PriorityControl' (Join-Path $dir 'priority.reg') /y 2>$null | Out-Null
        & reg.exe export 'HKLM\SYSTEM\CurrentControlSet\Control\DeviceGuard' (Join-Path $dir 'deviceguard.reg') /y 2>$null | Out-Null
        & reg.exe export 'HKCU\Control Panel\Mouse' (Join-Path $dir 'mouse.reg') /y 2>$null | Out-Null
        & reg.exe export 'HKCU\Control Panel\Accessibility' (Join-Path $dir 'accessibility.reg') /y 2>$null | Out-Null
        & reg.exe export 'HKLM\SYSTEM\CurrentControlSet\Services\kbdclass\Parameters' (Join-Path $dir 'kbdclass.reg') /y 2>$null | Out-Null
        & reg.exe export 'HKLM\SYSTEM\CurrentControlSet\Services\mouclass\Parameters' (Join-Path $dir 'mouclass.reg') /y 2>$null | Out-Null
        & reg.exe export 'HKLM\SOFTWARE\Microsoft\Windows\Dwm' (Join-Path $dir 'dwm.reg') /y 2>$null | Out-Null

        $valRoot = "$env:LOCALAPPDATA\VALORANT\Saved\Config"
        if (Test-Path $valRoot) {{
          $vb = Join-Path $dir 'ValorantConfig'
          New-Item -ItemType Directory -Path $vb -Force | Out-Null
          Get-ChildItem $valRoot -Recurse -Include 'GameUserSettings.ini','RiotUserSettings.ini' | Where-Object {{ $_.FullName -notmatch '_backup' }} | ForEach-Object {{
            $n = ($_.FullName.Substring($valRoot.Length + 1)) -replace '[\\/:]', '__'
            Copy-Item $_.FullName (Join-Path $vb $n) -Force
          }}
        }}
        $fnIni = "$env:LOCALAPPDATA\FortniteGame\Saved\Config\WindowsClient\GameUserSettings.ini"
        if (Test-Path $fnIni) {{ Copy-Item $fnIni (Join-Path $dir 'Fortnite_GameUserSettings.ini') -Force }}
        $apexCfg = "$env:USERPROFILE\Saved Games\Respawn\Apex\local\videoconfig.txt"
        if (Test-Path $apexCfg) {{ Copy-Item $apexCfg (Join-Path $dir 'Apex_videoconfig.txt') -Force }}
        $r6Root = "$env:USERPROFILE\Documents\My Games\Rainbow Six - Siege"
        if (Test-Path $r6Root) {{
          $r6b = Join-Path $dir 'R6Config'
          New-Item -ItemType Directory -Path $r6b -Force | Out-Null
          Get-ChildItem $r6Root -Recurse -Filter 'GameSettings.ini' | ForEach-Object {{
            $n = ($_.FullName.Substring($r6Root.Length + 1)) -replace '[\\/:]', '__'
            Copy-Item $_.FullName (Join-Path $r6b $n) -Force
          }}
        }}
        try {{
          Checkpoint-Computer -Description "BareFrame ({game_id}) Before Apply ($ts)" -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop
          Write-Output "[BACKUP] System Restore Point + Registry/Config backup saved to $dir"
        }} catch {{
          Write-Output "[BACKUP] Registry & Config backup saved to $dir (Restore Point skipped: created recently or System Protection off)"
        }}
        "#
    );
    let res = run_ps(&script);
    if !res.stdout.is_empty() {
        let _ = app.emit("tweaks:log", &res.stdout);
    }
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
    let all = build_tweaks(game_id);
    let sel_set: HashSet<&String> = selected_ids.iter().collect();
    let chosen: Vec<TweakDef> = all.into_iter().filter(|t| sel_set.contains(&t.meta.id)).collect();
    let total_steps = chosen.len() + 1;

    let _ = app.emit(
        "tweaks:progress",
        &TweakProgress {
            step: 0,
            total: total_steps,
            pct: 5,
            label: "Creating System Restore Point & backups…".into(),
            id: "backup".into(),
        },
    );
    create_backup(app, game_id);

    let mut results = Vec::new();
    let mut requires_reboot = false;

    for (idx, t) in chosen.iter().enumerate() {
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

        let full_script = format!("{}\n{}", PS_REG_HELPERS, t.apply_ps);
        let res = run_ps(&full_script);
        let out = if res.code != 0 && !res.stderr.is_empty() {
            if res.stdout.is_empty() {
                res.stderr
            } else {
                format!("{}\n{}", res.stdout, res.stderr)
            }
        } else if !res.stdout.is_empty() {
            res.stdout
        } else if !res.stderr.is_empty() {
            res.stderr
        } else {
            "[OK] Completed".into()
        };
        for l in out.lines() {
            let _ = app.emit("tweaks:log", l.to_string());
        }

        let status = if res.code != 0 {
            "ERROR"
        } else if out.contains("[SKIP]") {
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
            detail: out.lines().next().unwrap_or("").to_string(),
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
    let all = build_tweaks(game_id);
    let sel_set: HashSet<&String> = selected_ids.iter().collect();
    let chosen: Vec<TweakDef> = if selected_ids.is_empty() {
        all
    } else {
        all.into_iter().filter(|t| sel_set.contains(&t.meta.id)).collect()
    };

    for t in &chosen {
        let _ = app.emit("tweaks:log", format!("<- Restoring: {}...", t.meta.name));
        let full_script = format!("{}\n{}", PS_REG_HELPERS, t.revert_ps);
        let res = run_ps(&full_script);
        if !res.stdout.is_empty() {
            for l in res.stdout.lines() {
                let _ = app.emit("tweaks:log", l.to_string());
            }
        }
        if res.code != 0 && !res.stderr.is_empty() {
            for l in res.stderr.lines() {
                let _ = app.emit("tweaks:log", l.to_string());
            }
        }
    }

    RevertTweaksResponse {
        ok: true,
        reverted: chosen.len(),
    }
}
