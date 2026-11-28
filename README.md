# BareFrame — Native Rust FPS & Latency Optimizer

**BareFrame** is a 100% free, open-source (MIT) Windows 10/11 performance, 3D graphics, and latency suite written in **Native Rust (Tauri v2)** for competitive PC gamers (VALORANT, Counter-Strike 2, Fortnite, Apex Legends, Rainbow Six Siege).

- **Website & Downloads:** https://bareframe.github.io/BareFrame/
- **Releases:** https://github.com/BareFrame/BareFrame/releases
- **Support / Optional Tips (0% fee):** https://ko-fi.com/bareframe

## Core Capabilities
- **Native Rust Engine (`~4 MB` installer, zero Electron bloat):** Direct Win32 token/display/registry APIs, `sysinfo` process & memory scanner, multi-threaded hardware stress tests, and direct FFI into `nvapi64.dll`.
- **1-Click System Configuration:** Automatically creates a Windows System Restore Point and timestamped registry/config backups first, displays live step-by-step progress, and includes 1-click Restore Defaults.
- **12 Categorized Optimizations:** Grouped into `CPU & power`, `Hardware & network`, `Memory & security`, and `Game & graphics` (MMCSS Games High Priority, Global Timer & Static Desktop Tick, Ultimate Hybrid P-Core Power Plan, USB/HID Power-Saving OFF, GPU MSI-X & High Interrupt Priority, Wired Ethernet Low-Latency Mode, Memory Compression & Telemetry OFF, Windows Security Exclusions, Game Mode & High Priority IFEO, NVIDIA Instant Replay Cleanup, Game Display Configs, and Optional Memory Integrity / VBS OFF while keeping TPM 2.0 & Secure Boot ON).
- **Global 3D Graphics Presets (Auto-Detected NVIDIA / AMD / Intel):** `Ultra low`, `Low`, `Stock`, and `Native` presets applied directly to your Global 3D Control Panel (`nvapi64.dll` DRS on NVIDIA, Adrenalin UMD on AMD, Intel 3D) with engine-aware adjustments for your active game.
- **4 Hardware Stress Tests:** 35s sustained CPU clock test (catches PL1/thermal throttling), 20s WebGL2 GPU shader & thermal sensor test, 12s native 6-pass RAM copy bandwidth & bit-verification test, and 10s OS timer wake jitter + ping test.
- **Local VALORANT Statistics & Background Apps:** Parses local `ShooterGame*.log` files in ~1.5 ms and closes background memory/CPU hogs safely before matches.

## Privacy Policy
BareFrame runs **100% locally** and never collects or transmits personal data or usage telemetry. Its only network request is a read-only check against GitHub Releases (`api.github.com/repos/BareFrame/BareFrame/releases/latest`) for optional app updates. See [CODE_SIGNING_POLICY.md](./CODE_SIGNING_POLICY.md#6-privacy-policy) for full details.

## Code Signing Policy
Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/) *(application pending)*.  
Read our full [Code Signing Policy](./CODE_SIGNING_POLICY.md).

## Build & Test Locally
```bash
npm install
npm test         # Run native Rust unit & contract tests
npm run dev      # Launch live Tauri v2 development window
npm run build    # Build BareFrame NSIS installer & standalone executable
```
