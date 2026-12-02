/* ==========================================================================
   BareFrame Web — Side-Tab Navigation, Spring Physics & Live Frametime Trace
   ========================================================================== */

const prefersReducedMotion = () =>
  window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

class Spring1D {
  constructor(initialValue, { damping = 1.0, response = 0.32, onUpdate } = {}) {
    this.value = initialValue;
    this.target = initialValue;
    this.velocity = 0;
    this.damping = damping;
    this.response = response;
    this.onUpdate = onUpdate || (() => {});
    this.raf = null;
    this.lastTime = 0;
  }

  setImmediate(val) {
    this.stop();
    this.value = val;
    this.target = val;
    this.velocity = 0;
    this.onUpdate(val);
  }

  animateTo(target, { velocity = null, damping = this.damping, response = this.response } = {}) {
    this.target = target;
    this.damping = damping;
    this.response = response;
    if (velocity !== null) this.velocity = velocity;

    if (prefersReducedMotion()) {
      this.setImmediate(target);
      return;
    }

    if (!this.raf) {
      this.lastTime = performance.now();
      this.raf = requestAnimationFrame(this._tick);
    }
  }

  stop() {
    if (this.raf) {
      cancelAnimationFrame(this.raf);
      this.raf = null;
    }
  }

  _tick = (now) => {
    const dt = Math.min(0.032, (now - this.lastTime) / 1000);
    this.lastTime = now;
    const omega = (2 * Math.PI) / Math.max(0.05, this.response);
    const k = omega * omega;
    const c = 2 * this.damping * omega;
    const accel = -k * (this.value - this.target) - c * this.velocity;
    this.velocity += accel * dt;
    this.value += this.velocity * dt;

    if (Math.abs(this.value - this.target) < 0.02 && Math.abs(this.velocity) < 0.2) {
      this.value = this.target;
      this.velocity = 0;
      this.onUpdate(this.value);
      this.raf = null;
      return;
    }

    this.onUpdate(this.value);
    this.raf = requestAnimationFrame(this._tick);
  };
}

function projectMomentum(velocityPxPerSec, decelerationRate = 0.992) {
  return ((velocityPxPerSec / 1000) * decelerationRate) / (1 - decelerationRate);
}

function rubberband(overshoot, dimension, constant = 0.55) {
  return (overshoot * dimension * constant) / (dimension + constant * Math.abs(overshoot));
}

/* --------------------------------------------------------------------------
   1. Exact 24 Tweaks (1-to-1 parity with src-tauri/src/tweaks.rs)
   -------------------------------------------------------------------------- */
const TWEAKS_DATA = [
  {
    id: 'mmcss_scheduler',
    name: 'Game thread scheduling',
    category: 'CPU & power',
    filterGroup: 'Kernel & CPU',
    reboot: 'Restart',
    opt: false,
    log: '[OK] MMCSS Games=High/Priority 6, SystemResponsiveness=0, Win32PrioritySeparation=0x26',
    desc: 'Raises Multimedia Class Scheduler priority for active games and tightens foreground thread quantum allocation for consistent frame delivery.',
    commands: 'HKLM\\...\\Multimedia\\SystemProfile -> SystemResponsiveness=0, NetworkThrottlingIndex=0xffffffff\nHKLM\\...\\Tasks\\Games -> GPU Priority=8, Priority=6, Scheduling Category=High\nHKLM\\...\\PriorityControl -> Win32PrioritySeparation=0x26',
    revert: 'Restores SystemResponsiveness=20, Games Priority=2 (Medium/Normal), and Win32PrioritySeparation=2.',
  },
  {
    id: 'kernel_timer',
    name: 'System timer & power throttling',
    category: 'CPU & power',
    filterGroup: 'Kernel & CPU',
    reboot: 'Restart',
    opt: false,
    log: '[OK] GlobalTimerRes=1, PowerThrottlingOff=1, DisablePagingExecutive=1, DynamicTick=Off',
    desc: 'Stabilizes Windows 11 timer resolution across processes, disables Power Throttling, keeps kernel pages in physical memory on 16 GB+ PCs, and disables dynamic tick on desktops (skipped on laptops).',
    commands: 'HKLM\\...\\Session Manager\\kernel -> GlobalTimerResolutionRequests=1\nHKLM\\...\\Power\\PowerThrottling -> PowerThrottlingOff=1\nDisablePagingExecutive=1 (>=16 GB RAM) & bcdedit /set disabledynamictick yes (desktop only)',
    revert: 'Removes GlobalTimerResolutionRequests and PowerThrottlingOff, resets DisablePagingExecutive=0, and deletes disabledynamictick.',
  },
  {
    id: 'power_plan',
    name: 'High performance power plan',
    category: 'CPU & power',
    filterGroup: 'Kernel & CPU',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Ultimate/High Performance active: 0% core parking, P-core priority, USB/PCIe suspend OFF',
    desc: 'Activates Ultimate or High Performance power plan, disables processor core parking, enables aggressive boost, prefers P-cores on hybrid CPUs, and disables PCIe Link State Power Management.',
    commands: 'powercfg -duplicatescheme e9a42b02-d5df-448d-aa00-03f14749eb61\npowercfg /setacvalueindex SCHEME_CURRENT -> Core Parking 100%, Hetero Policy=2, USB/PCIe Suspend=0',
    revert: 'Switches back to Balanced power plan (381b4222-f694-41f0-9685-ff5bb260df2e) with default USB and hetero policies.',
  },
  {
    id: 'raw_mouse_input',
    name: '1:1 linear mouse response',
    category: 'Input & USB',
    filterGroup: 'Kernel & CPU',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Disabled Windows pointer acceleration & wrote 1:1 linear SmoothMouseX/Y curves',
    desc: 'Disables Enhance Pointer Precision (MouseSpeed=0, Thresholds=0) and writes exact 1:1 linear SmoothMouseXCurve & SmoothMouseYCurve binary tables.',
    commands: 'HKCU\\Control Panel\\Mouse -> MouseSpeed="0", MouseThreshold1="0", MouseThreshold2="0"\nSmoothMouseXCurve & SmoothMouseYCurve -> 40-byte 1:1 linear tables',
    revert: 'Restores MouseSpeed="1", MouseThreshold1="6", MouseThreshold2="10", and default Windows mouse curves.',
  },
  {
    id: 'hid_queue_size',
    name: 'Mouse & keyboard input queue',
    category: 'Input & USB',
    filterGroup: 'Kernel & CPU',
    reboot: 'Restart',
    opt: false,
    log: '[OK] Set MouseDataQueueSize=32 & KeyboardDataQueueSize=32',
    desc: 'Tightens mouclass and kbdclass ring buffers from 100 down to 32 packets while preserving all Windows HID class driver parameters — reducing input queue latency while staying drop-free on 1000–8000 Hz peripherals.',
    commands: 'HKLM\\SYSTEM\\CurrentControlSet\\Services\\mouclass\\Parameters -> MouseDataQueueSize=32\nHKLM\\SYSTEM\\CurrentControlSet\\Services\\kbdclass\\Parameters -> KeyboardDataQueueSize=32',
    revert: 'Restores MouseDataQueueSize=100 and KeyboardDataQueueSize=100 while preserving and verifying stock Windows HID driver parameters.',
  },
  {
    id: 'accessibility_hotkeys',
    name: 'Sticky & Filter key popups off',
    category: 'Input & USB',
    filterGroup: 'Kernel & CPU',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Disabled Sticky Keys, Filter Keys & Toggle Keys shortcut popups',
    desc: 'Disables Sticky Keys (5x Shift), Filter Keys (8s R-Shift), and Toggle Keys hotkey interruptions so rapid crouch/walk inputs never minimize your game.',
    commands: 'HKCU\\Control Panel\\Accessibility\\StickyKeys -> Flags="506"\nKeyboard Response -> Flags="122", ToggleKeys -> Flags="58"',
    revert: 'Restores standard Accessibility Flags ("510", "126", "62").',
  },
  {
    id: 'usb_power',
    name: 'USB & HID power-saving',
    category: 'Input & USB',
    filterGroup: 'Power & Hardware',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Disabled power-saving on USB/HID devices',
    desc: 'Disables device power-saving across USB Root Hubs, mice, and keyboards to prevent suspend-related input stutter.',
    commands: 'WMI root\\wmi -> MSPower_DeviceEnable (USB|HID) -> Enable=$false',
    revert: 'Re-enables MSPower_DeviceEnable = $true on modified USB and HID devices.',
  },
  {
    id: 'ethernet_latency',
    name: 'Ethernet low-latency mode',
    category: 'Hardware & network',
    filterGroup: 'Network & Memory',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Configured low-latency properties & RSS on Ethernet',
    desc: 'Disables Energy-Efficient Ethernet (EEE), Advanced EEE, Green Ethernet, Flow Control, and Interrupt Moderation while enabling Receive Side Scaling (RSS).',
    commands: 'Set-NetAdapterAdvancedProperty -> EEE, Advanced EEE, Green Ethernet, Flow Control, Interrupt Moderation = Disabled; RSS = Enabled',
    revert: 'Re-enables EEE, Green Ethernet, Interrupt Moderation, and Flow Control (Rx & Tx Enabled) on the wired adapter.',
  },
  {
    id: 'tcp_nodelay',
    name: 'TCP Nagle\'s algorithm & QoS reserve',
    category: 'Hardware & network',
    filterGroup: 'Network & Memory',
    reboot: 'Instant',
    opt: false,
    log: '[OK] TCPNoDelay=1 & TcpAckFrequency=1 on active interface(s), QoS reserve=0%',
    desc: 'Sets TcpAckFrequency=1 and TCPNoDelay=1 on active IPv4 interfaces to eliminate delayed-ACK packet bundling, and removes Windows QoS bandwidth reservation.',
    commands: 'HKLM\\...\\Tcpip\\Parameters\\Interfaces\\{GUID} -> TcpAckFrequency=1, TCPNoDelay=1\nHKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\Psched -> NonBestEffortLimit=0',
    revert: 'Removes TcpAckFrequency, TCPNoDelay, MaxUserPort, TcpTimedWaitDelay, and NonBestEffortLimit.',
  },
  {
    id: 'wifi_antispike',
    name: 'Wi-Fi coalescing & MIMO power-save off',
    category: 'Hardware & network',
    filterGroup: 'Network & Memory',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Disabled Wi-Fi Packet Coalescing & MIMO SMPS power-saving',
    desc: 'Disables Packet Coalescing and MIMO Power Save (SMPS) on wireless adapters to prevent periodic 40–120 ms ping spikes over Wi-Fi.',
    commands: 'Wireless NetAdapter -> Packet Coalescing = Disabled, MIMO Power Save Mode = No SMPS',
    revert: 'Restores Packet Coalescing = Enabled and MIMO Power Save Mode = Auto SMPS.',
  },
  {
    id: 'nvme_storage',
    name: 'NVMe MSI-X & NTFS low-latency I/O',
    category: 'Hardware & network',
    filterGroup: 'Network & Memory',
    reboot: 'Restart',
    opt: false,
    log: '[OK] Enabled MSI-X on NVMe controller; NTFS 8.3 names OFF, encryption overhead OFF, TRIM ON',
    desc: 'Enables MSI-X interrupts on PCIe NVMe controllers, disables legacy DOS 8.3 short-filename creation and NTFS encryption overhead, and verifies SSD TRIM.',
    commands: 'HKLM\\...\\Enum\\PCI (Service=stornvme) -> MSISupported=1\nfsutil 8dot3name set 1; fsutil behavior set disableencryption 1; disabledeletenotification 0',
    revert: 'Restores fsutil 8dot3name set 2 and disableencryption 0.',
  },
  {
    id: 'gpu_msi',
    name: 'GPU interrupt mode (MSI-X)',
    category: 'Game & graphics',
    filterGroup: 'Power & Hardware',
    reboot: 'Restart',
    opt: false,
    log: '[OK] Enabled MSI-X & High Interrupt Priority on GPU PCIe device(s)',
    desc: 'Detects your NVIDIA (VEN_10DE) or AMD (VEN_1002) PCIe GPU and GPU audio controller, ensuring Message Signaled Interrupts (MSI-X) and High interrupt priority are enabled.',
    commands: 'HKLM\\SYSTEM\\CurrentControlSet\\Enum\\PCI\\(VEN_10DE|VEN_1002)\\...\nMSISupported=1, Affinity Policy\\DevicePriority=3',
    revert: 'Removes custom DevicePriority override so Windows falls back to default GPU interrupt priority.',
  },
  {
    id: 'hags_flip_model',
    name: 'Hardware GPU scheduling & Flip Model',
    category: 'Game & graphics',
    filterGroup: 'Power & Hardware',
    reboot: 'Restart',
    opt: false,
    log: '[OK] Enabled HAGS (HwSchMode=2) & DirectX Windowed Flip Model (SwapEffectUpgradeEnable=1)',
    desc: 'Enables Hardware-Accelerated GPU Scheduling (HwSchMode=2) and DirectX Flip-Model Optimizations for Windowed Games so borderless DX11 games match fullscreen latency.',
    commands: 'HKLM\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers -> HwSchMode=2\nHKCU\\Software\\Microsoft\\DirectX\\UserGpuPreferences -> DirectXUserGlobalSettings="SwapEffectUpgradeEnable=1;"',
    revert: 'Removes SwapEffectUpgradeEnable=1 token from DirectXUserGlobalSettings.',
  },
  {
    id: 'user_gaming',
    name: 'Game Mode & CPU/I/O priority',
    category: 'Game & graphics',
    filterGroup: 'Power & Hardware',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Game Mode ON, Game Bar Capture OFF, IFEO CpuPriority=3 & IoPriority=3',
    desc: 'Enables Windows Game Mode, disables Xbox Game Bar background capture and background UWP apps, disables transparency/animations, and sets High CPU & I/O priority.',
    commands: 'AutoGameModeEnabled=1, GameDVR_Enabled=0, AppCaptureEnabled=0, GlobalUserDisabled=1\nIFEO\\<game.exe>\\PerfOptions -> CpuPriorityClass=3, IoPriority=3',
    revert: 'Restores background UWP apps, default desktop animation timings, and removes the IFEO priority keys.',
  },
  {
    id: 'game_config',
    name: 'Game display & config',
    category: 'Game & graphics',
    filterGroup: 'Power & Hardware',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Configured local program display & graphics settings (backups saved)',
    desc: 'Backs up local configs first, then applies display and frame-pacing settings for your selected game without touching sensitivity, resolution, or crosshairs.',
    commands: 'VALORANT: sg.*Quality=0, ImproveClarity=False\nCS2 / Apex: DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE\nFortnite / R6: MotionBlur & VSync off',
    revert: 'Original untouched config copies are stored in Documents\\BareFrame\\backups\\ and AppCompat overrides are removed cleanly.',
  },
  {
    id: 'nvidia_shadowplay',
    name: 'NVIDIA Instant Replay & telemetry',
    category: 'Game & graphics',
    filterGroup: 'Power & Hardware',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Disabled NVIDIA ShadowPlay background recording & NvTelemetryContainer',
    desc: 'Clears ShadowPlay / Instant Replay background capture flags (RecEnabled and DwmDvrEnabledV1) and disables NvTelemetryContainer if present.',
    commands: 'HKCU\\Software\\NVIDIA Corporation\\Global\\ShadowPlay\\NVSPCAPS -> RecEnabled=0, DwmDvrEnabledV1=0\nService NvTelemetryContainer -> Disabled',
    revert: 'Restores NvTelemetryContainer to Manual; re-enable Instant Replay anytime in NVIDIA App (Alt+Z).',
  },
  {
    id: 'mpo_toggle',
    name: 'Disable Multiplane Overlay (MPO)',
    category: 'Game & graphics',
    filterGroup: 'Power & Hardware',
    reboot: 'Restart',
    opt: true,
    log: '[OK] Disabled DWM Multiplane Overlay (OverlayTestMode=5, Restart required)',
    desc: 'Optional fix that sets DWM OverlayTestMode=5 to eliminate multi-monitor mixed-refresh micro-stutters, alt-tab black screens, and browser flicker.',
    commands: 'HKLM\\SOFTWARE\\Microsoft\\Windows\\Dwm -> OverlayTestMode=5',
    revert: 'Deletes OverlayTestMode to restore default Windows DWM Multiplane Overlay.',
  },
  {
    id: 'nvidia_pstate',
    name: 'Lock NVIDIA boost clock (P-State 0)',
    category: 'Game & graphics',
    filterGroup: 'Power & Hardware',
    reboot: 'Restart',
    opt: true,
    log: '[OK] Locked P-State 0 (DisableDynamicPstate=1) on NVIDIA adapter',
    desc: 'Optional enthusiast setting that sets DisableDynamicPstate=1 on your NVIDIA adapter so CPU-bound esports games never downclock mid-round.',
    commands: 'HKLM\\...\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\000x (VEN_10DE) -> DisableDynamicPstate=1',
    revert: 'Deletes DisableDynamicPstate to restore normal idle GPU power saving.',
  },
  {
    id: 'edge_webview_bloat',
    name: 'Stop Edge background respawn',
    category: 'Windows debloat',
    filterGroup: 'Gaming & Opt-In',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Disabled Microsoft Edge Startup Boost & Background Mode respawn',
    desc: 'Disables Microsoft Edge Startup Boost and Background Mode policies so Edge stops silently spawning 6–10 background renderer processes in RAM.',
    commands: 'HKLM & HKCU\\SOFTWARE\\Policies\\Microsoft\\Edge -> StartupBoostEnabled=0, BackgroundModeEnabled=0',
    revert: 'Removes StartupBoostEnabled and BackgroundModeEnabled policy keys.',
  },
  {
    id: 'win11_ai_widgets',
    name: 'Copilot, Recall, Widgets & Bing Start off',
    category: 'Windows debloat',
    filterGroup: 'Gaming & Opt-In',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Disabled Copilot, Recall AI, Taskbar Widgets & Bing Start Search',
    desc: 'Disables Windows Copilot, AI Recall snapshots, Taskbar Widgets WebView2 daemon, Start Menu Bing web search HTTP stalls, and silent suggested app installs.',
    commands: 'WindowsCopilot\\TurnOffWindowsCopilot=1, WindowsAI\\DisableAIDataAnalysis=1\nDsh\\AllowNewsAndInterests=0, Explorer\\DisableSearchBoxSuggestions=1',
    revert: 'Removes Copilot, Recall, Widgets, and Start Search policy overrides.',
  },
  {
    id: 'extra_services',
    name: 'Trim idle Windows services',
    category: 'Windows debloat',
    filterGroup: 'Gaming & Opt-In',
    reboot: 'Instant',
    opt: true,
    log: '[OK] Disabled MapsBroker, Geolocation (lfsvc), RetailDemo, Fax & Windows Insider services',
    desc: 'Optional trim that disables MapsBroker, Geolocation, RetailDemo, Fax, and Windows Insider services while keeping Xbox Auth, Bluetooth, Printing, Audio, and Anti-Cheat untouched.',
    commands: 'Stop & Disable Services: MapsBroker, lfsvc, RetailDemo, Fax, wisvc',
    revert: 'Restores MapsBroker, lfsvc, RetailDemo, Fax, and wisvc to Manual startup.',
  },
  {
    id: 'memory_services',
    name: 'Memory & background services',
    category: 'Memory & security',
    filterGroup: 'Network & Memory',
    reboot: 'Restart',
    opt: false,
    log: '[OK] Memory Compression OFF, SysMain/DiagTrack/WerSvc disabled, DeliveryOpt OFF, NTFS tuned',
    desc: 'Turns off Memory Compression on 16 GB+ PCs, disables SysMain, DiagTrack, WerSvc, and CEIP scheduled tasks, stops P2P Delivery Optimization uploads, and reduces NTFS last-access writes.',
    commands: 'Disable-MMAgent -MemoryCompression (>=16 GB)\nDisable SysMain, DiagTrack, WerSvc & CEIP tasks; DODownloadMode=0; fsutil disablelastaccess 1 / memoryusage 2',
    revert: 'Re-enables Memory Compression, SysMain, DiagTrack, WerSvc (Manual), Delivery Optimization, and NTFS defaults.',
  },
  {
    id: 'defender_exclusions',
    name: 'Windows Security exclusions',
    category: 'Memory & security',
    filterGroup: 'Gaming & Opt-In',
    reboot: 'Instant',
    opt: false,
    log: '[OK] Added Windows Security exclusions for active program profile folders',
    desc: 'Adds your selected game install and AppData folders to Windows Security exclusions to prevent mid-session shader compilation stalls.',
    commands: 'Add-MpPreference -ExclusionPath <detected game folders for active profile>',
    revert: 'Removes BareFrame folder exclusions via Remove-MpPreference.',
  },
  {
    id: 'baremetal_vbs',
    name: 'Memory Integrity (VBS)',
    category: 'Memory & security',
    filterGroup: 'Gaming & Opt-In',
    reboot: 'Restart',
    opt: true,
    log: '[OK] VBS=0 & hypervisorlaunchtype=Off (Restart required)',
    desc: 'Optional setting that disables Windows Virtualization-Based Security (VBS), Memory Integrity (HVCI), and Hyper-V launch to remove hypervisor overhead in CPU-bound games. Leaves TPM 2.0 and Secure Boot enabled.',
    commands: 'HKLM\\...\\DeviceGuard -> EnableVirtualizationBasedSecurity=0, HVCI Enabled=0\nbcdedit /set hypervisorlaunchtype off',
    revert: 'Sets EnableVirtualizationBasedSecurity=1, HVCI Enabled=1, and bcdedit /set hypervisorlaunchtype auto.',
  },
];

/* --------------------------------------------------------------------------
   2. Side-Tab Navigation + Dual Spring Pills + Hash Deep-Link Support (#download etc.)
   -------------------------------------------------------------------------- */
const TAB_ORDER = ['overview', 'telemetry', 'changes', 'download', 'questions'];
const sideNav = document.getElementById('side-nav');
const sideActivePill = document.getElementById('side-active-pill');
const sideHoverPill = document.getElementById('side-hover-pill');
const sideTabs = [...sideNav.querySelectorAll('.side-tab')];
const workspace = document.getElementById('workspace');
const scrollProgBar = document.getElementById('scroll-progress-bar');

let activeTabId = 'overview';

const sideActiveY = new Spring1D(0, {
  damping: 1.0,
  response: 0.26,
  onUpdate: (y) => {
    sideActivePill.style.transform = `translate3d(0, ${y.toFixed(2)}px, 0)`;
  },
});

const sideHoverY = new Spring1D(0, {
  damping: 1.0,
  response: 0.22,
  onUpdate: (y) => {
    sideHoverPill.style.transform = `translate3d(0, ${y.toFixed(2)}px, 0)`;
  },
});

const scrollProgSpring = new Spring1D(0, {
  damping: 1.0,
  response: 0.18,
  onUpdate: (pct) => {
    scrollProgBar.style.width = `${Math.max(0, Math.min(100, pct)).toFixed(2)}%`;
  },
});

function syncWorkspaceScroll() {
  const maxScroll = workspace.scrollHeight - workspace.clientHeight;
  if (maxScroll <= 12) {
    scrollProgSpring.setImmediate(0);
    return;
  }
  scrollProgSpring.animateTo((workspace.scrollTop / maxScroll) * 100);
}
workspace.addEventListener('scroll', syncWorkspaceScroll, { passive: true });

function moveSidePill(btn, immediate = false) {
  if (!btn || !sideActivePill) return;
  sideActivePill.style.height = `${btn.offsetHeight}px`;
  if (immediate) sideActiveY.setImmediate(btn.offsetTop);
  else sideActiveY.animateTo(btn.offsetTop);
}

let hoverPillShown = false;
sideTabs.forEach((tab) => {
  tab.addEventListener('pointerenter', () => {
    if (!hoverPillShown) {
      sideHoverY.setImmediate(tab.offsetTop);
      hoverPillShown = true;
    } else {
      sideHoverY.animateTo(tab.offsetTop);
    }
    sideHoverPill.style.height = `${tab.offsetHeight}px`;
    sideHoverPill.style.opacity = '1';
  });
});
sideNav.addEventListener('pointerleave', () => {
  sideHoverPill.style.opacity = '0';
  hoverPillShown = false;
});

function switchTab(tabId, { immediate = false, updateHash = true } = {}) {
  if (!TAB_ORDER.includes(tabId)) tabId = 'overview';
  const prevIdx = TAB_ORDER.indexOf(activeTabId);
  const nextIdx = TAB_ORDER.indexOf(tabId);
  const dirClass = nextIdx >= prevIdx ? 'enter-down' : 'enter-up';
  const changed = tabId !== activeTabId;
  activeTabId = tabId;

  let activeBtn = null;
  sideTabs.forEach((t) => {
    const isMatch = t.dataset.tab === tabId;
    t.classList.toggle('active', isMatch);
    t.setAttribute('aria-selected', String(isMatch));
    if (isMatch) activeBtn = t;
  });
  moveSidePill(activeBtn, immediate);

  document.querySelectorAll('.tab-view').forEach((v) => {
    const isTarget = v.id === tabId;
    v.classList.remove('enter-down', 'enter-up');
    v.classList.toggle('active', isTarget);
    if (isTarget && !immediate && changed) {
      void v.offsetWidth;
      v.classList.add(dirClass);
    }
  });

  workspace.scrollTop = 0;
  scrollProgSpring.setImmediate(0);

  if (updateHash && window.location.hash !== `#${tabId}`) {
    history.replaceState(null, '', `#${tabId}`);
  }

  // Re-sync measurements for controls that were hidden before switching to this tab
  requestAnimationFrame(() => {
    if (tabId === 'overview') {
      const act = traceTabsWrap.querySelector('.trace-tab.active');
      if (act) positionTraceThumb(act, true);
      if (prefersReducedMotion()) drawTraceFrame(0);
    } else if (tabId === 'telemetry') {
      const act = segWrap.querySelector('.seg-btn.active');
      if (act) positionSegThumb(act, true);
    } else if (tabId === 'changes') {
      const act = filterGroup.querySelector('.filter-chip.active');
      if (act) positionFilterPill(act, true);
    }
    syncWorkspaceScroll();
  });
}

sideTabs.forEach((btn) => {
  btn.addEventListener('pointerdown', () => switchTab(btn.dataset.tab));
  btn.addEventListener('click', () => switchTab(btn.dataset.tab));
});

document.querySelectorAll('[data-tab-link]').forEach((el) => {
  el.addEventListener('click', (e) => {
    e.preventDefault();
    switchTab(el.dataset.tabLink);
  });
});

window.addEventListener('hashchange', () => {
  const h = window.location.hash.replace(/^#/, '');
  if (TAB_ORDER.includes(h)) switchTab(h, { updateHash: false });
});

// Subtle magnetic micro-pull (±3px) on primary/cobalt CTA buttons
if (!prefersReducedMotion()) {
  document.querySelectorAll('.btn-primary, .btn-cobalt').forEach((btn) => {
    btn.addEventListener('pointermove', (e) => {
      const r = btn.getBoundingClientRect();
      const dx = ((e.clientX - (r.left + r.width / 2)) / (r.width / 2)) * 3;
      const dy = ((e.clientY - (r.top + r.height / 2)) / (r.height / 2)) * 2;
      btn.style.transform = `translate3d(${dx.toFixed(2)}px, ${dy.toFixed(2)}px, 0)`;
    });
    btn.addEventListener('pointerleave', () => {
      btn.style.transform = '';
    });
  });
}

/* --------------------------------------------------------------------------
   3. Signature Interactive Frametime Oscilloscope (Orange -> Cobalt)
   -------------------------------------------------------------------------- */
const canvas = document.getElementById('frametime-canvas');
const ctx = canvas.getContext('2d');
const traceTabsWrap = document.getElementById('trace-mode-switch');
const traceThumb = document.getElementById('trace-switch-thumb');
const traceButtons = [...traceTabsWrap.querySelectorAll('.trace-tab')];
const traceFpsEl = document.getElementById('trace-fps');
const traceDipsEl = document.getElementById('trace-dips');
const traceLatEl = document.getElementById('trace-lat');
const vbsChk = document.getElementById('demo-vbs-chk');

let blendVal = 1;
const blendSpring = new Spring1D(1, {
  damping: 1.0,
  response: 0.42,
  onUpdate: (v) => {
    blendVal = Math.max(0, Math.min(1, v));
    updateTraceReadouts();
    if (prefersReducedMotion()) drawTraceFrame(0);
  },
});

const traceThumbX = new Spring1D(0, {
  damping: 1.0,
  response: 0.28,
  onUpdate: (x) => {
    traceThumb.style.transform = `translateX(${x.toFixed(2)}px)`;
  },
});

function positionTraceThumb(btn, immediate = false) {
  const r = btn.getBoundingClientRect();
  const pr = traceTabsWrap.getBoundingClientRect();
  if (r.width === 0) return;
  const pad = parseFloat(getComputedStyle(traceTabsWrap).paddingLeft) || 0;
  traceThumb.style.width = `${r.width}px`;
  const x = r.left - pr.left - pad;
  if (immediate) traceThumbX.setImmediate(x);
  else traceThumbX.animateTo(x);
}

let vbsBlend = 1;
const vbsBlendSpring = new Spring1D(1, {
  damping: 1.0,
  response: 0.34,
  onUpdate: (v) => {
    vbsBlend = Math.max(0, Math.min(1, v));
    updateTraceReadouts();
    if (prefersReducedMotion()) drawTraceFrame(0);
  },
});

function getTunedTargets() {
  return {
    spike: 4.6 + (4.1 - 4.6) * vbsBlend,
    timer: 0.5,
  };
}

function updateTraceReadouts() {
  const tuned = getTunedTargets();
  const spike = (9.4 + (tuned.spike - 9.4) * blendVal).toFixed(1);
  const timer = (15.6 + (tuned.timer - 15.6) * blendVal).toFixed(1);
  traceFpsEl.textContent = blendVal > 0.65 ? (vbsBlend > 0.5 ? 'Steady' : 'Smooth') : blendVal > 0.25 ? 'Improving' : 'Spiky';
  traceDipsEl.textContent = `${spike} ms`;
  traceLatEl.textContent = `${timer} ms`;
  traceFpsEl.style.color = blendVal > 0.5 ? '#5c95eb' : '#ffa46b';
  traceDipsEl.style.color = blendVal > 0.5 ? '#f4f6fa' : '#f96a1b';
}

function selectTraceMode(mode, immediate = false) {
  traceButtons.forEach((b) => {
    const active = b.dataset.mode === mode;
    b.classList.toggle('active', active);
    b.setAttribute('aria-selected', String(active));
    if (active) positionTraceThumb(b, immediate);
  });
  blendSpring.animateTo(mode === 'tuned' ? 1 : 0);
}

traceButtons.forEach((b) => {
  b.addEventListener('pointerdown', () => selectTraceMode(b.dataset.mode));
  b.addEventListener('click', () => selectTraceMode(b.dataset.mode));
});
vbsChk.addEventListener('change', () => vbsBlendSpring.animateTo(vbsChk.checked ? 1 : 0));

let hoverNormX = null;
const clickRipples = [];
canvas.addEventListener('pointermove', (e) => {
  const rect = canvas.getBoundingClientRect();
  hoverNormX = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
  if (prefersReducedMotion()) drawTraceFrame(0);
});
canvas.addEventListener('pointerdown', (e) => {
  if (prefersReducedMotion()) return;
  const rect = canvas.getBoundingClientRect();
  const normX = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
  clickRipples.push({ normX, start: performance.now() });
});
canvas.addEventListener('pointerleave', () => {
  hoverNormX = null;
  if (prefersReducedMotion()) drawTraceFrame(0);
});

const SAMPLES = 120;
function sampleStockMs(idx, phase) {
  const t = idx * 0.34 + phase;
  const base = 4.65 + Math.sin(t * 0.7) * 0.55 + Math.cos(t * 1.9) * 0.4;
  const spike = Math.pow(Math.max(0, Math.sin(t * 0.47 + 0.8)), 10) * 4.4
              + Math.pow(Math.max(0, Math.cos(t * 0.83)), 14) * 3.1;
  return Math.min(9.6, base + spike);
}

function sampleTunedMs(idx, phase) {
  const t = idx * 0.34 + phase;
  const vbsAdj = (1 - vbsBlend) * 0.32;
  const base = 3.35 + vbsAdj + Math.sin(t * 0.65) * 0.18 + Math.cos(t * 1.7) * 0.1;
  const mildBump = Math.pow(Math.max(0, Math.sin(t * 0.47 + 0.8)), 16) * (0.8 + (1 - vbsBlend) * 0.65);
  return base + mildBump;
}

function drawTraceFrame(phase) {
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  if (!w || !h) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);

  const msToY = (ms) => {
    const clamped = Math.max(1.8, Math.min(10.2, ms));
    return h - ((clamped - 1.8) / (10.2 - 1.8)) * (h - 24) - 12;
  };

  ctx.strokeStyle = 'rgba(226, 234, 248, 0.06)';
  ctx.lineWidth = 1;
  for (const g of [3, 6, 8]) {
    const gy = msToY(g);
    ctx.beginPath();
    ctx.moveTo(0, gy);
    ctx.lineTo(w, gy);
    ctx.stroke();
  }

  const y240 = msToY(4.16);
  ctx.save();
  ctx.strokeStyle = 'rgba(92, 149, 235, 0.45)';
  ctx.setLineDash([4, 4]);
  ctx.beginPath();
  ctx.moveTo(0, y240);
  ctx.lineTo(w, y240);
  ctx.stroke();
  ctx.restore();

  if (blendVal > 0.15) {
    ctx.beginPath();
    for (let i = 0; i < SAMPLES; i++) {
      const x = (i / (SAMPLES - 1)) * w;
      const y = msToY(sampleStockMs(i, phase));
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = `rgba(249, 106, 27, ${(0.24 * blendVal).toFixed(3)})`;
    ctx.lineWidth = 1.4;
    ctx.stroke();
  }

  const r = Math.round(249 + (27 - 249) * blendVal);
  const g = Math.round(106 + (86 - 106) * blendVal);
  const b = Math.round(27 + (184 - 27) * blendVal);
  const lineColor = `rgb(${r}, ${g}, ${b})`;

  let lastX = 0;
  let lastY = 0;
  ctx.beginPath();
  for (let i = 0; i < SAMPLES; i++) {
    const x = (i / (SAMPLES - 1)) * w;
    const ms = sampleStockMs(i, phase) * (1 - blendVal) + sampleTunedMs(i, phase) * blendVal;
    const y = msToY(ms);
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
    lastX = x;
    lastY = y;
  }
  ctx.strokeStyle = lineColor;
  ctx.lineWidth = 2.4;
  ctx.lineJoin = 'round';
  ctx.stroke();

  ctx.lineTo(w, h);
  ctx.lineTo(0, h);
  ctx.closePath();
  const grad = ctx.createLinearGradient(0, 0, 0, h);
  grad.addColorStop(0, `rgba(${r}, ${g}, ${b}, 0.22)`);
  grad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
  ctx.fillStyle = grad;
  ctx.fill();

  ctx.beginPath();
  ctx.arc(lastX - 2, lastY, 3.5, 0, Math.PI * 2);
  ctx.fillStyle = '#ffffff';
  ctx.fill();

  const nowTs = performance.now();
  for (let ri = clickRipples.length - 1; ri >= 0; ri--) {
    const rip = clickRipples[ri];
    const age = (nowTs - rip.start) / 560;
    if (age >= 1) {
      clickRipples.splice(ri, 1);
      continue;
    }
    const eased = 1 - Math.pow(1 - age, 3);
    const rx = rip.normX * w;
    const rms = sampleStockMs(rip.normX * (SAMPLES - 1), phase) * (1 - blendVal) + sampleTunedMs(rip.normX * (SAMPLES - 1), phase) * blendVal;
    const ry = msToY(rms);
    ctx.beginPath();
    ctx.arc(rx, ry, 5 + eased * 24, 0, Math.PI * 2);
    ctx.strokeStyle = `rgba(${r}, ${g}, ${b}, ${(1 - age) * 0.7})`;
    ctx.lineWidth = 1.6;
    ctx.stroke();
  }

  if (hoverNormX !== null) {
    const idx = hoverNormX * (SAMPLES - 1);
    const ms = sampleStockMs(idx, phase) * (1 - blendVal) + sampleTunedMs(idx, phase) * blendVal;
    const hx = hoverNormX * w;
    const hy = msToY(ms);

    ctx.save();
    ctx.strokeStyle = 'rgba(244, 246, 250, 0.28)';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(hx, 0);
    ctx.lineTo(hx, h);
    ctx.stroke();

    ctx.beginPath();
    ctx.arc(hx, hy, 5, 0, Math.PI * 2);
    ctx.fillStyle = lineColor;
    ctx.fill();
    ctx.lineWidth = 2;
    ctx.strokeStyle = '#ffffff';
    ctx.stroke();

    const label = `${ms.toFixed(2)} ms (${Math.round(1000 / ms)} FPS)`;
    ctx.font = '500 11px "JetBrains Mono", Consolas, monospace';
    const tw = ctx.measureText(label).width + 16;
    const bx = Math.min(w - tw - 8, Math.max(8, hx - tw / 2));
    const by = hy > 44 ? hy - 34 : hy + 12;
    ctx.fillStyle = 'rgba(23, 30, 42, 0.94)';
    ctx.strokeStyle = 'rgba(226, 234, 248, 0.18)';
    ctx.beginPath();
    ctx.roundRect(bx, by, tw, 24, 6);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#f4f6fa';
    ctx.fillText(label, bx + 8, by + 15.5);
    ctx.restore();
  }
}

let tracePhase = 0;
let lastTraceTs = 0;
function animateTrace(ts) {
  if (!lastTraceTs) lastTraceTs = ts;
  const dt = Math.min(0.05, (ts - lastTraceTs) / 1000);
  lastTraceTs = ts;
  if (activeTabId === 'overview') {
    tracePhase += dt * 1.15;
    drawTraceFrame(tracePhase);
  }
  requestAnimationFrame(animateTrace);
}

if (prefersReducedMotion()) drawTraceFrame(0);
else requestAnimationFrame(animateTrace);

/* --------------------------------------------------------------------------
   4. Dry-Run PowerShell Log Drawer
   -------------------------------------------------------------------------- */
const btnDryRun = document.getElementById('btn-run-dry');
const dryCollapse = document.getElementById('dry-run-collapse');
const demoProgBar = document.getElementById('demo-progress-bar');
const demoProgText = document.getElementById('demo-progress-text');
const demoProgPct = document.getElementById('demo-progress-pct');
const demoConsole = document.getElementById('demo-console');

const dryProgSpring = new Spring1D(0, {
  damping: 1.0,
  response: 0.28,
  onUpdate: (v) => {
    const c = Math.max(0, Math.min(100, v));
    demoProgBar.style.width = `${c.toFixed(1)}%`;
    demoProgPct.textContent = `${Math.round(c)}%`;
  },
});

let dryTimer = null;
btnDryRun.addEventListener('click', () => {
  clearInterval(dryTimer);
  const steps = vbsChk.checked ? TWEAKS_DATA : TWEAKS_DATA.filter((t) => !t.opt);
  dryCollapse.classList.add('is-open');
  btnDryRun.disabled = true;
  btnDryRun.textContent = 'Running…';
  demoConsole.textContent = '[BACKUP] Checkpoint-Computer "BareFrame Before Optimize"\n[BACKUP] Exported mmcss.reg, priority.reg, deviceguard.reg, game configs';
  dryProgSpring.setImmediate(6);
  selectTraceMode('tuned');

  let i = 0;
  dryTimer = setInterval(() => {
    if (i >= steps.length) {
      clearInterval(dryTimer);
      dryProgSpring.animateTo(100);
      demoProgText.textContent = `Complete (${steps.length} tweaks applied with backups saved)`;
      btnDryRun.disabled = false;
      btnDryRun.textContent = 'Replay dry-run log';
      return;
    }
    const item = steps[i];
    demoProgText.textContent = `${i + 1} of ${steps.length}: ${item.name}`;
    dryProgSpring.animateTo(((i + 1) / steps.length) * 100);
    demoConsole.textContent += `\n${item.log}`;
    demoConsole.scrollTop = demoConsole.scrollHeight;
    i++;
  }, prefersReducedMotion() ? 35 : 165);
});

/* --------------------------------------------------------------------------
   5. Benchmark Comparison Table + Spring Tabs
   -------------------------------------------------------------------------- */
const BENCH_TABLES = {
  tdm: [
    { metric: 'Thread scheduling (MMCSS)', before: '20% reserved, Medium priority', after: '0% reserved, High / Priority 6', delta: 'Steadier frame pacing', cls: '' },
    { metric: 'System timer resolution', before: 'Variable (up to 15.6 ms)', after: 'Consistent 0.5 ms global timer', delta: 'Tighter frame timing', cls: 'crimson' },
    { metric: 'CPU core parking & power', before: 'Balanced plan, cores parked', after: 'High/Ultimate, 0% parking', delta: 'Instant boost response', cls: '' },
    { metric: 'Background overlays & bloat', before: 'Copilot, Widgets, Game DVR on', after: 'Disabled, Edge respawn off', delta: 'Fewer background stalls', cls: '' },
  ],
  comp: [
    { metric: 'Windows pointer response', before: 'Acceleration curve enabled', after: 'Exact 1:1 linear curve', delta: 'Consistent aim feel', cls: 'crimson' },
    { metric: 'Mouse & keyboard queue', before: '100-packet ring buffer', after: '32-packet low-latency queue', delta: 'Snappier peripheral I/O', cls: '' },
    { metric: 'USB & Ethernet power saving', before: 'Selective suspend & EEE on', after: 'Disabled + RSS enabled', delta: 'No sleep-wake hitches', cls: '' },
    { metric: 'TCP & Wi-Fi packet bundling', before: 'Delayed ACK & coalescing on', after: 'TCPNoDelay + Wi-Fi anti-spike', delta: 'Smoother online hit-reg', cls: '' },
  ],
  dips: [
    { metric: 'GPU interrupts & Flip Model', before: 'Default priority, legacy DX11', after: 'MSI-X High + Windowed Flip', delta: 'Lower display latency', cls: '' },
    { metric: '3D Control Panel presets', before: 'Power-saving driver defaults', after: 'Max performance & low latency', delta: 'Prevents downclocks', cls: '' },
    { metric: 'Memory & NVMe overhead', before: 'Memory Compression & SysMain', after: 'Off (16 GB+) & NVMe MSI-X', delta: 'No page-stall spikes', cls: '' },
    { metric: 'Memory Integrity (VBS)', before: 'Hypervisor active (HVCI on)', after: 'Optional bare-metal (VBS = 0)', delta: 'Removes CPU hypervisor tax', cls: 'crimson' },
  ],
};

const segWrap = document.getElementById('bench-segmented');
const segThumb = document.getElementById('segmented-thumb');
const segButtons = [...segWrap.querySelectorAll('.seg-btn')];
const compareTbody = document.getElementById('compare-tbody');

const segThumbX = new Spring1D(0, {
  damping: 1.0,
  response: 0.28,
  onUpdate: (x) => {
    segThumb.style.transform = `translateX(${x.toFixed(2)}px)`;
  },
});

function positionSegThumb(btn, immediate = false) {
  const r = btn.getBoundingClientRect();
  const pr = segWrap.getBoundingClientRect();
  if (r.width === 0) return;
  const pad = parseFloat(getComputedStyle(segWrap).paddingLeft) || 0;
  segThumb.style.width = `${r.width}px`;
  const x = r.left - pr.left - pad;
  if (immediate) segThumbX.setImmediate(x);
  else segThumbX.animateTo(x);
}

function selectBenchView(btn, immediate = false) {
  segButtons.forEach((b) => {
    const active = b === btn;
    b.classList.toggle('active', active);
    b.setAttribute('aria-selected', String(active));
  });
  positionSegThumb(btn, immediate);
  const rows = BENCH_TABLES[btn.dataset.view];
  compareTbody.innerHTML = rows
    .map(
      (r, idx) => `
      <tr style="animation-delay:${idx * 32}ms">
        <td class="col-metric">${r.metric}</td>
        <td class="col-before">${r.before}</td>
        <td class="col-after">${r.after}</td>
        <td class="col-delta ${r.cls}">${r.delta}</td>
      </tr>`
    )
    .join('');
}

segButtons.forEach((b) => {
  b.addEventListener('pointerdown', () => selectBenchView(b));
  b.addEventListener('click', () => selectBenchView(b));
});

/* --------------------------------------------------------------------------
   6. 5-Stage Progression Slider
   -------------------------------------------------------------------------- */
const STAGES = [
  { score: 40, delta: 'Baseline', baseline: true, cap: 'Default Windows 10/11 with background telemetry, parked CPU cores, pointer acceleration, power-saving NICs, and VBS running.' },
  { score: 64, delta: '+24 pts', baseline: false, cap: 'MMCSS game scheduling, consistent 0.5 ms timer resolution, 0% core parking, 1:1 linear mouse curve, and low-latency HID queues.' },
  { score: 76, delta: '+36 pts', baseline: false, cap: 'TCPNoDelay, Energy-Efficient Ethernet off, Wi-Fi anti-spike, USB power-saving off, and NVMe MSI-X with NTFS overhead trimmed.' },
  { score: 90, delta: '+50 pts', baseline: false, cap: 'GPU MSI-X High priority, HAGS & Windowed Flip Model, 3D driver presets, Memory Compression off (16 GB+), and Windows debloat.' },
  { score: 100, delta: 'Full bare-metal', baseline: false, cap: 'Optional bare-metal VBS toggle removes hypervisor overhead for maximum CPU-bound frame pacing while keeping TPM 2.0 and Secure Boot enabled.' },
];

const track = document.getElementById('scrubber-track');
const knob = document.getElementById('scrubber-knob');
const fill = document.getElementById('scrubber-fill');
const sFps = document.getElementById('scrubber-fps');
const sCap = document.getElementById('scrubber-caption');
const sDelta = document.getElementById('scrubber-delta');
const stopBtns = [...track.querySelectorAll('.stage-stop')];
const detentDots = [...document.querySelectorAll('#scrubber-detents .detent-dot')];

let stageIdx = 4;
const stageNorm = (i) => (i + 0.5) / STAGES.length;

const stageSpring = new Spring1D(0.9, {
  damping: 0.9,
  response: 0.3,
  onUpdate: (norm) => {
    const pct = norm * 100;
    knob.style.left = `${pct}%`;
    fill.style.width = `${Math.max(0, Math.min(100, pct))}%`;
    detentDots.forEach((d, i) => d.classList.toggle('active', norm >= stageNorm(i) - 0.02));
  },
});

const stageFpsSpring = new Spring1D(100, {
  damping: 1.0,
  response: 0.28,
  onUpdate: (v) => {
    sFps.innerHTML = `${Math.round(v)} <small>/100 score</small>`;
  },
});

function applyStage(idx, immediate = false) {
  const changed = idx !== stageIdx;
  stageIdx = idx;
  const st = STAGES[idx];
  if (immediate) stageFpsSpring.setImmediate(st.score);
  else stageFpsSpring.animateTo(st.score);
  sCap.textContent = st.cap;
  sDelta.textContent = st.delta;
  sDelta.classList.toggle('baseline', st.baseline);
  if (changed && !immediate) {
    sDelta.classList.remove('is-pop');
    void sDelta.offsetWidth;
    sDelta.classList.add('is-pop');
  }
  track.setAttribute('aria-valuenow', String(idx));
  stopBtns.forEach((b, i) => b.classList.toggle('active', i === idx));
}

stageSpring.setImmediate(stageNorm(4));
applyStage(4, true);

stopBtns.forEach((btn) => {
  btn.addEventListener('pointerdown', (e) => {
    e.stopPropagation();
    const idx = Number(btn.dataset.stage);
    applyStage(idx);
    stageSpring.animateTo(stageNorm(idx), { damping: 1.0, response: 0.28 });
  });
});

let dragging = false;
let grabOffset = 0;
let historyPts = [];

track.addEventListener('pointerdown', (e) => {
  track.setPointerCapture(e.pointerId);
  dragging = true;
  track.classList.add('is-dragging');
  stageSpring.stop();
  const rect = track.getBoundingClientRect();
  const kRect = knob.getBoundingClientRect();
  const kCenter = kRect.left + kRect.width / 2;
  if (Math.abs(e.clientX - kCenter) <= kRect.width * 1.4) {
    grabOffset = e.clientX - kCenter;
  } else {
    grabOffset = 0;
    const raw = (e.clientX - rect.left) / rect.width;
    const clamped = Math.max(stageNorm(0), Math.min(stageNorm(STAGES.length - 1), raw));
    stageSpring.setImmediate(clamped);
    applyStage(Math.max(0, Math.min(STAGES.length - 1, Math.floor(raw * STAGES.length))));
  }
  historyPts = [{ x: e.clientX, t: performance.now() }];
});

track.addEventListener('pointermove', (e) => {
  if (!dragging) return;
  const rect = track.getBoundingClientRect();
  const minX = rect.width * stageNorm(0);
  const maxX = rect.width * stageNorm(STAGES.length - 1);
  let x = e.clientX - grabOffset - rect.left;
  if (x < minX) x = minX + rubberband(x - minX, rect.width * 0.2);
  else if (x > maxX) x = maxX + rubberband(x - maxX, rect.width * 0.2);

  stageSpring.setImmediate(x / rect.width);
  const nearest = Math.max(0, Math.min(STAGES.length - 1, Math.floor((x / rect.width) * STAGES.length)));
  if (nearest !== stageIdx) applyStage(nearest);

  const now = performance.now();
  historyPts.push({ x: e.clientX, t: now });
  while (historyPts.length > 5 && now - historyPts[0].t > 100) historyPts.shift();
});

function endDrag() {
  if (!dragging) return;
  dragging = false;
  track.classList.remove('is-dragging');
  const rect = track.getBoundingClientRect();
  let vel = 0;
  if (historyPts.length >= 2) {
    const dt = (historyPts[historyPts.length - 1].t - historyPts[0].t) / 1000;
    if (dt > 0.005) vel = (historyPts[historyPts.length - 1].x - historyPts[0].x) / dt;
  }
  const projected = stageSpring.value * rect.width + projectMomentum(vel, 0.99);
  const target = Math.max(0, Math.min(STAGES.length - 1, Math.floor((projected / rect.width) * STAGES.length)));
  applyStage(target);
  stageSpring.animateTo(stageNorm(target), {
    velocity: vel / rect.width,
    damping: Math.abs(vel) > 200 ? 0.85 : 1.0,
    response: 0.3,
  });
}

track.addEventListener('pointerup', endDrag);
track.addEventListener('pointercancel', endDrag);
track.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowLeft' && stageIdx > 0) {
    applyStage(stageIdx - 1);
    stageSpring.animateTo(stageNorm(stageIdx), { damping: 1.0, response: 0.28 });
  } else if (e.key === 'ArrowRight' && stageIdx < STAGES.length - 1) {
    applyStage(stageIdx + 1);
    stageSpring.animateTo(stageNorm(stageIdx), { damping: 1.0, response: 0.28 });
  }
});

/* --------------------------------------------------------------------------
   7. Filterable 12-Tweak Accordion (Spring Filter Pill + Command Copy)
   -------------------------------------------------------------------------- */
const manifestRowsEl = document.getElementById('manifest-rows');
const filterGroup = document.getElementById('tweak-filters');
const filterPill = document.getElementById('filter-pill');
const filterChips = [...filterGroup.querySelectorAll('.filter-chip')];
let activeFilter = 'all';
const openRows = new Set(['mmcss_scheduler']);

const filterPillX = new Spring1D(0, {
  damping: 1.0,
  response: 0.26,
  onUpdate: (x) => {
    filterPill.style.transform = `translate3d(${x.toFixed(2)}px, 0, 0)`;
  },
});
const filterPillW = new Spring1D(64, {
  damping: 1.0,
  response: 0.26,
  onUpdate: (w) => {
    filterPill.style.width = `${w.toFixed(2)}px`;
  },
});

function positionFilterPill(chip, immediate = false) {
  if (!chip || !filterPill || chip.offsetWidth === 0) return;
  const x = chip.offsetLeft - 4;
  const w = chip.offsetWidth;
  filterPill.style.top = `${chip.offsetTop}px`;
  filterPill.style.height = `${chip.offsetHeight}px`;
  if (immediate) {
    filterPillX.setImmediate(x);
    filterPillW.setImmediate(w);
  } else {
    filterPillX.animateTo(x);
    filterPillW.animateTo(w);
  }
}

function renderManifest() {
  const list = activeFilter === 'all'
    ? TWEAKS_DATA
    : TWEAKS_DATA.filter((t) => t.filterGroup === activeFilter);

  manifestRowsEl.innerHTML = list
    .map((t, idx) => {
      const open = openRows.has(t.id);
      return `
        <div class="manifest-row ${open ? 'is-open' : ''}" data-row-id="${t.id}" style="animation:rowFadeIn 220ms cubic-bezier(0.22,1,0.36,1) ${idx * 18}ms both">
          <button type="button" class="manifest-trigger" data-tweak-id="${t.id}" aria-expanded="${open}">
            <span class="m-title">${t.name}</span>
            <span class="m-cat">${t.category}</span>
            <span class="m-reboot">${t.reboot}</span>
            <span class="m-kind ${t.opt ? 'opt' : ''}">${t.opt ? 'Opt-in' : 'Standard'}</span>
            <span class="m-sign" aria-hidden="true">${open ? '−' : '+'}</span>
          </button>
          <div class="manifest-collapse">
            <div class="manifest-collapse-inner">
              <div class="manifest-body">
                <div>
                  <h4>What it changes</h4>
                  <p>${t.desc}</p>
                  <h4>How Restore Defaults undoes it</h4>
                  <p>${t.revert}</p>
                </div>
                <div>
                  <div class="manifest-code-head">
                    <h4>Exact Windows targets</h4>
                    <button type="button" class="copy-cmd-btn" data-copy-id="${t.id}">Copy</button>
                  </div>
                  <pre class="manifest-code mono">${t.commands}</pre>
                </div>
              </div>
            </div>
          </div>
        </div>`;
    })
    .join('');

  manifestRowsEl.querySelectorAll('.manifest-trigger').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = btn.dataset.tweakId;
      const row = btn.closest('.manifest-row');
      const willOpen = !openRows.has(id);
      if (willOpen) openRows.add(id);
      else openRows.delete(id);
      row.classList.toggle('is-open', willOpen);
      btn.setAttribute('aria-expanded', String(willOpen));
      btn.querySelector('.m-sign').textContent = willOpen ? '−' : '+';
    });
  });

  manifestRowsEl.querySelectorAll('.copy-cmd-btn').forEach((btn) => {
    btn.addEventListener('click', async (e) => {
      e.stopPropagation();
      const tweak = TWEAKS_DATA.find((x) => x.id === btn.dataset.copyId);
      if (!tweak) return;
      try {
        await navigator.clipboard.writeText(tweak.commands);
        btn.textContent = 'Copied';
        btn.classList.add('copied');
        clearTimeout(btn._t);
        btn._t = setTimeout(() => {
          btn.textContent = 'Copy';
          btn.classList.remove('copied');
        }, 1600);
      } catch {}
    });
  });
}

filterChips.forEach((chip) => {
  chip.addEventListener('pointerdown', () => {
    activeFilter = chip.dataset.cat;
    filterChips.forEach((c) => c.classList.toggle('active', c === chip));
    positionFilterPill(chip);
    renderManifest();
  });
});

/* --------------------------------------------------------------------------
   8. Smooth Animated FAQ <details> Disclosure
   -------------------------------------------------------------------------- */
if (!prefersReducedMotion()) {
  document.querySelectorAll('.faq-item').forEach((details) => {
    const summary = details.querySelector('summary');
    const content = details.querySelector('p');
    if (!summary || !content) return;
    summary.addEventListener('click', (e) => {
      e.preventDefault();
      if (details.open) {
        const anim = content.animate(
          [
            { opacity: 1, maxHeight: `${content.scrollHeight}px`, marginBottom: '1.2rem' },
            { opacity: 0, maxHeight: '0px', marginBottom: '0px' },
          ],
          { duration: 200, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' }
        );
        anim.onfinish = () => { details.open = false; };
      } else {
        details.open = true;
        content.animate(
          [
            { opacity: 0, maxHeight: '0px', marginBottom: '0px' },
            { opacity: 1, maxHeight: `${content.scrollHeight}px`, marginBottom: '1.2rem' },
          ],
          { duration: 240, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' }
        );
      }
    });
  });
}

/* --------------------------------------------------------------------------
   9. Initial Boot & Resize Sync
   -------------------------------------------------------------------------- */
window.addEventListener('resize', () => {
  const activeSide = sideNav.querySelector('.side-tab.active');
  if (activeSide) moveSidePill(activeSide, true);
  const activeTrace = traceTabsWrap.querySelector('.trace-tab.active');
  if (activeTrace) positionTraceThumb(activeTrace, true);
  const activeBench = segWrap.querySelector('.seg-btn.active');
  if (activeBench) positionSegThumb(activeBench, true);
  const activeChip = filterGroup.querySelector('.filter-chip.active');
  if (activeChip) positionFilterPill(activeChip, true);
});

selectBenchView(segButtons[0], true);
renderManifest();
requestAnimationFrame(() => {
  selectTraceMode('tuned', true);
  const initialHash = window.location.hash.replace(/^#/, '');
  const startTab = TAB_ORDER.includes(initialHash) ? initialHash : 'overview';
  switchTab(startTab, { immediate: true, updateHash: false });
});
