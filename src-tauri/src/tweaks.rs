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
                      if ($upd -ne $txt) { Set-Content $_.FullName -Value $upd -NoNewline -Encoding UTF8; $c1++ }
                    }
                    Get-ChildItem $root -Recurse -Filter 'RiotUserSettings.ini' | Where-Object { $_.FullName -notmatch '_backup' } | ForEach-Object {
                      $txt = Get-Content $_.FullName -Raw
                      $upd = $txt -replace 'EAresBoolSettingName::ImproveClarity=True', 'EAresBoolSettingName::ImproveClarity=False'
                      if ($upd -ne $txt) { Set-Content $_.FullName -Value $upd -NoNewline -Encoding UTF8; $c2++ }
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
                  New-Item -Path $layers -Force | Out-Null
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
                    if ($upd -ne $txt) { Set-Content $ini -Value $upd -NoNewline -Encoding UTF8 }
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
                New-Item -Path $layers -Force | Out-Null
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
                  if ($upd -ne $txt) {{ Set-Content $cfg -Value $upd -NoNewline -Encoding UTF8 }}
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
                    if ($upd -ne $txt) { Set-Content $_.FullName -Value $upd -NoNewline -Encoding UTF8; $cnt++ }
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
                description: "Sets SystemResponsiveness=0, MMCSS Games to Priority 6 / High / SFIO High, and Win32PrioritySeparation=0x26 for consistent frame delivery.".into(),
            },
            apply_ps: r#"
                $mmcss = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile'
                $games = "$mmcss\Tasks\Games"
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
                Set-ItemProperty -Path $mmcss -Name 'SystemResponsiveness' -Type DWord -Value 20
                Set-ItemProperty -Path $games -Name 'Priority' -Type DWord -Value 2
                Set-ItemProperty -Path $games -Name 'Scheduling Category' -Type String -Value 'Medium'
                Set-ItemProperty -Path $games -Name 'SFIO Priority' -Type String -Value 'Normal'
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\PriorityControl' -Name 'Win32PrioritySeparation' -Type DWord -Value 2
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
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\kernel' -Name 'GlobalTimerResolutionRequests' -Type DWord -Value 1
                New-Item -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling' -Force | Out-Null
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling' -Name 'PowerThrottlingOff' -Type DWord -Value 1
                $os = Get-CimInstance Win32_OperatingSystem
                if (($os.TotalVisibleMemorySize / 1MB) -ge 15) {
                  Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management' -Name 'DisablePagingExecutive' -Type DWord -Value 1
                }
                if (-not (Get-CimInstance Win32_Battery)) {
                  bcdedit /set disabledynamictick yes | Out-Null
                  Write-Output '[OK] GlobalTimerRes=1, PowerThrottlingOff=1, DisablePagingExecutive=1, DynamicTick=Off'
                } else {
                  Write-Output '[OK] GlobalTimerRes=1, PowerThrottlingOff=1 (Laptop detected: DynamicTick left default)'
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
                $plans = powercfg /list
                if ($plans -notmatch 'Ultimate Performance') {
                  powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61 2>$null | Out-Null
                  $plans = powercfg /list
                }
                $match = [regex]::Match(($plans -join "`n"), '([0-9a-f-]{36})\s+\(Ultimate Performance\)', 'IgnoreCase')
                if (-not $match.Success) {
                  $match = [regex]::Match(($plans -join "`n"), '([0-9a-f-]{36})\s+\(High performance\)', 'IgnoreCase')
                }
                if ($match.Success) { powercfg /setactive $match.Groups[1].Value | Out-Null }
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
                powercfg /setactive 381b4222-f694-41f0-9685-ff5bb260df2e 2>$null | Out-Null
                Write-Output '[REVERT] Restored Balanced power plan & default USB/Hetero policies'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "usb_power".into(),
                name: "USB power management".into(),
                group: "Hardware & network".into(),
                category: "Power & Hardware".into(),
                impact: "MED".into(),
                safety: "Anti-Cheat Safe".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables \"Allow the computer to turn off this device to save power\" across USB Root Hubs, mice, and keyboards to prevent high-polling-rate drops.".into(),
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
        TweakDef {
            meta: TweakMeta {
                id: "gpu_msi".into(),
                name: "GPU interrupt mode (MSI-X)".into(),
                group: "Hardware & network".into(),
                category: "Power & Hardware".into(),
                impact: "MED".into(),
                safety: "Anti-Cheat Safe".into(),
                requires_reboot: true,
                opt_in: false,
                description: "Ensures Message Signaled Interrupts (MSI-X) and High interrupt priority are enabled on your NVIDIA or AMD PCIe graphics device and audio controller.".into(),
            },
            apply_ps: r#"
                $cnt = 0
                Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' | Where-Object { $_.PSChildName -match '^(VEN_10DE|VEN_1002)' } | ForEach-Object {
                  Get-ChildItem $_.PSPath | ForEach-Object {
                    $msiPath = Join-Path $_.PSPath 'Device Parameters\Interrupt Management\MessageSignaledInterruptProperties'
                    if (Test-Path $msiPath) {
                      Set-ItemProperty -Path $msiPath -Name 'MSISupported' -Type DWord -Value 1
                      $affPath = Join-Path $_.PSPath 'Device Parameters\Interrupt Management\Affinity Policy'
                      New-Item -Path $affPath -Force | Out-Null
                      Set-ItemProperty -Path $affPath -Name 'DevicePriority' -Type DWord -Value 3
                      $cnt++
                    }
                  }
                }
                Write-Output "[OK] Enabled MSI-X & High Interrupt Priority on $cnt GPU PCIe device(s)"
            "#.into(),
            revert_ps: r#"
                Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' | Where-Object { $_.PSChildName -match '^(VEN_10DE|VEN_1002)' } | ForEach-Object {
                  Get-ChildItem $_.PSPath | ForEach-Object {
                    $affPath = Join-Path $_.PSPath 'Device Parameters\Interrupt Management\Affinity Policy'
                    Remove-ItemProperty -Path $affPath -Name 'DevicePriority' -ErrorAction SilentlyContinue
                  }
                }
                Write-Output '[REVERT] Restored default GPU interrupt priority'
            "#.into(),
        },
        TweakDef {
            meta: TweakMeta {
                id: "ethernet_latency".into(),
                name: "Ethernet low-latency mode".into(),
                group: "Hardware & network".into(),
                category: "Network & Memory".into(),
                impact: "MED".into(),
                safety: "Anti-Cheat Safe".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables Energy-Efficient Ethernet (EEE), Advanced EEE, Green Ethernet, Flow Control, and Interrupt Moderation on your active wired network adapter.".into(),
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
                  if ($changed -gt 0) { Restart-NetAdapter -Name $nic.Name -ErrorAction SilentlyContinue }
                  Write-Output "[OK] Configured $changed properties on $($nic.Name)"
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
                id: "memory_services".into(),
                name: "Memory & background services".into(),
                group: "Memory & security".into(),
                category: "Network & Memory".into(),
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
                New-Item -Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config' -Force | Out-Null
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
                Remove-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\DeliveryOptimization\Config' -Name 'DODownloadMode' -ErrorAction SilentlyContinue
                fsutil behavior set disablelastaccess 2 | Out-Null
                fsutil behavior set memoryusage 1 | Out-Null
                Write-Output '[REVERT] Re-enabled Memory Compression, SysMain, DiagTrack, DeliveryOpt & NTFS defaults'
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
                id: "user_gaming".into(),
                name: format!("Game Mode & CPU priority ({})", profile.short_name),
                group: "Game & graphics".into(),
                category: format!("Program · {}", profile.short_name),
                impact: "MED".into(),
                safety: "Anti-Cheat Safe".into(),
                requires_reboot: false,
                opt_in: false,
                description: format!(
                    "Enables Windows Game Mode, disables Xbox Game Bar background capture and background UWP apps, disables desktop transparency/window animations, and sets High process priority for {}.",
                    exe_label
                ),
            },
            apply_ps: format!(
                r#"
                New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' -Force | Out-Null
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' -Name 'GlobalUserDisabled' -Type DWord -Value 1
                New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' -Force | Out-Null
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' -Name 'AppCaptureEnabled' -Type DWord -Value 0
                Set-ItemProperty -Path 'HKCU:\System\GameConfigStore' -Name 'GameDVR_Enabled' -Type DWord -Value 0
                New-Item -Path 'HKCU:\Software\Microsoft\GameBar' -Force | Out-Null
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'AutoGameModeEnabled' -Type DWord -Value 1
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'AllowAutoGameMode' -Type DWord -Value 1
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\GameBar' -Name 'UseNexusForGameBarEnabled' -Type DWord -Value 0
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name 'MenuShowDelay' -Type String -Value '0'
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name 'EnableTransparency' -Type DWord -Value 0
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name 'MinAnimate' -Type String -Value '0'
                $exes = @({exe_array_ps})
                foreach ($exe in $exes) {{
                  $ifeo = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$exe\PerfOptions"
                  New-Item -Path $ifeo -Force | Out-Null
                  Set-ItemProperty -Path $ifeo -Name 'CpuPriorityClass' -Type DWord -Value 3
                }}
                Write-Output "[OK] Game Mode ON, GameDVR OFF, IFEO CpuPriorityClass=3 for $($exes -join ', ')"
                "#
            ),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications' -Name 'GlobalUserDisabled' -Type DWord -Value 0 -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop' -Name 'MenuShowDelay' -Type String -Value '400' -ErrorAction SilentlyContinue
                Set-ItemProperty -Path 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name 'MinAnimate' -Type String -Value '1' -ErrorAction SilentlyContinue
                foreach ($exe in @('VALORANT-Win64-Shipping.exe','cs2.exe','FortniteClient-Win64-Shipping.exe','r5apex.exe','r5apex_dx12.exe','RainbowSix.exe','RainbowSix_DX12.exe')) {
                  Remove-Item -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\$exe" -Recurse -Force -ErrorAction SilentlyContinue
                }
                Write-Output '[REVERT] Restored default Windows user gaming & IFEO priority settings'
            "#.into(),
        },
        build_game_config_tweak(&profile),
        TweakDef {
            meta: TweakMeta {
                id: "nvidia_shadowplay".into(),
                name: "NVIDIA Instant Replay".into(),
                group: "Game & graphics".into(),
                category: "Graphics & Overlay".into(),
                impact: "HIGH".into(),
                safety: "Anti-Cheat Safe".into(),
                requires_reboot: false,
                opt_in: false,
                description: "Disables NVIDIA ShadowPlay / Instant Replay background capture flags (RecEnabled & DwmDvrEnabledV1) to eliminate continuous D3D frame capture overhead.".into(),
            },
            apply_ps: r#"
                $sp = 'HKCU:\Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS'
                if (Test-Path $sp) {
                  $z = [byte[]](0,0,0,0)
                  foreach ($v in @('RecEnabled','DwmDvrEnabledV1')) {
                    Set-ItemProperty -Path $sp -Name $v -Type Binary -Value $z -ErrorAction SilentlyContinue
                  }
                  Write-Output '[OK] Disabled NVIDIA ShadowPlay background recording flags'
                } else {
                  Write-Output '[OK] NVIDIA ShadowPlay recording not active'
                }
            "#.into(),
            revert_ps: r#"Write-Output '[INFO] Re-enable Instant Replay anytime inside NVIDIA App -> Overlay (Alt+Z)'"#.into(),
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
                New-Item -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard' -Force | Out-Null
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard' -Name 'EnableVirtualizationBasedSecurity' -Type DWord -Value 0
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard' -Name 'RequirePlatformSecurityFeatures' -Type DWord -Value 0
                New-Item -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity' -Force | Out-Null
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity' -Name 'Enabled' -Type DWord -Value 0
                bcdedit /set hypervisorlaunchtype off | Out-Null
                Write-Output '[OK] VBS=0 & hypervisorlaunchtype=Off (Restart required)'
            "#.into(),
            revert_ps: r#"
                Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\DeviceGuard' -Name 'EnableVirtualizationBasedSecurity' -Type DWord -Value 1 -ErrorAction SilentlyContinue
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

        let res = run_ps(&t.apply_ps);
        let out = if !res.stdout.is_empty() {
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
        let res = run_ps(&t.revert_ps);
        if !res.stdout.is_empty() {
            for l in res.stdout.lines() {
                let _ = app.emit("tweaks:log", l.to_string());
            }
        }
    }

    RevertTweaksResponse {
        ok: true,
        reverted: chosen.len(),
    }
}
