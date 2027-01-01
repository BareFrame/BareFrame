/* ==========================================================================
   BareFrame Website — Interactive App Preview & 45-Tweak Explorer
   Synced with src-tauri/src/tweaks.rs (45 total: 40 recommended + 5 opt-in)
   ========================================================================== */

const APP_VERSION = '0.2.12';

const TWEAK_GROUPS = [
  'ALL',
  'CPU & power',
  'Input & USB',
  'Hardware & network',
  'Game & graphics',
  'Windows debloat',
  'Memory & security',
];

const TWEAKS = [
  // CPU & power (6)
  { id: 'mmcss_scheduler', name: 'Game thread scheduling', group: 'CPU & power', impact: 'HIGH', optIn: false, desc: 'Tunes MMCSS Games priority and foreground Win32PrioritySeparation for steady frame delivery.', undo: 'Restores stock MMCSS Games priority and Win32PrioritySeparation defaults.' },
  { id: 'kernel_timer', name: 'System timer & power throttling', group: 'CPU & power', impact: 'HIGH', optIn: false, desc: 'Enables GlobalTimerResolutionRequests and disables Windows Power Throttling for foreground games.', undo: 'Removes GlobalTimerResolutionRequests and PowerThrottlingOff overrides.' },
  { id: 'power_plan', name: 'High performance power plan', group: 'CPU & power', impact: 'HIGH', optIn: false, desc: 'Activates Ultimate/High Performance power plan with 0% core parking and PCIe link power management off.', undo: 'Switches back to Balanced power plan and restores stock USB/PCIe policies.' },
  { id: 'cpu_idle_states', name: 'CPU idle demotion & boost policy', group: 'CPU & power', impact: 'HIGH', optIn: false, desc: 'Tightens desktop AC processor idle demotion/promotion thresholds to reduce core wake latency.', undo: 'Restores default Windows CPU idle demotion/promotion thresholds.' },
  { id: 'cpu_pcore_pin', name: 'Hybrid CPU P-Core priority', group: 'CPU & power', impact: 'HIGH', optIn: false, desc: 'Prefers Performance Cores (P-cores) over E-cores for foreground game threads on Intel 12th–15th Gen CPUs.', undo: 'Restores default Windows Heterogeneous Thread Scheduling policy.' },
  { id: 'fast_startup_off', name: 'Disable Windows Fast Startup', group: 'CPU & power', impact: 'MED', optIn: false, desc: 'Disables hybrid hibernation boot (HiberbootEnabled=0) so every reboot starts with a clean kernel and driver state.', undo: 'Restores Windows Fast Startup (HiberbootEnabled=1).' },

  // Input & USB (5)
  { id: 'raw_mouse_input', name: '1:1 linear mouse response', group: 'Input & USB', impact: 'HIGH', optIn: false, desc: 'Disables Enhance Pointer Precision and writes 1:1 linear SmoothMouseX/Y curves.', undo: 'Restores stock Windows mouse acceleration curves.' },
  { id: 'hid_queue_size', name: 'Mouse & keyboard input queue', group: 'Input & USB', impact: 'HIGH', optIn: false, desc: 'Tightens mouclass and kbdclass ring buffer depth while preserving all Windows HID class driver parameters.', undo: 'Restores default 100-packet Windows HID input queue depth.' },
  { id: 'csrss_priority', name: 'Input subsystem priority', group: 'Input & USB', impact: 'MED', optIn: false, desc: 'Elevates csrss.exe CPU/I/O priority class via IFEO PerfOptions for smoother pointer delivery under load.', undo: 'Removes custom IFEO PerfOptions keys for csrss.exe.' },
  { id: 'accessibility_hotkeys', name: 'Disable Sticky & Filter Keys popups', group: 'Input & USB', impact: 'LOW', optIn: false, desc: 'Prevents Shift/Ctrl hotkey popups from minimizing fullscreen games.', undo: 'Restores stock Windows Accessibility shortcut flags.' },
  { id: 'usb_power', name: 'USB & HID power-saving off', group: 'Input & USB', impact: 'MED', optIn: false, desc: 'Disables device power-saving on USB hubs and HID devices to prevent suspend-related input stutter.', undo: 'Re-enables default USB/HID device power management.' },

  // Hardware & network (10)
  { id: 'ethernet_latency', name: 'Ethernet low-latency mode', group: 'Hardware & network', impact: 'HIGH', optIn: false, desc: 'Disables Energy-Efficient Ethernet, Interrupt Moderation, and Flow Control on wired NICs.', undo: 'Restores default NIC power-saving and interrupt moderation.' },
  { id: 'tcp_nodelay', name: 'TCP NoDelay & ACK frequency', group: 'Hardware & network', impact: 'HIGH', optIn: false, desc: 'Disables Nagle algorithm (TCPNoDelay=1, TcpAckFrequency=1) on active network interfaces.', undo: 'Removes TCPNoDelay and TcpAckFrequency overrides.' },
  { id: 'wifi_antispike', name: 'Wi-Fi anti-lag spike', group: 'Hardware & network', impact: 'HIGH', optIn: false, desc: 'Disables background Wi-Fi roaming scans and power-saving that cause periodic ping spikes.', undo: 'Restores default Wi-Fi roaming and power-saving behavior.' },
  { id: 'net_routing_opt', name: 'Direct routing & RSS multi-core', group: 'Hardware & network', impact: 'HIGH', optIn: false, desc: 'Enables Receive Side Scaling (RSS) and disables Delivery Optimization P2P bandwidth sharing.', undo: 'Restores default Windows network routing and RSS settings.' },
  { id: 'pc_network_stack', name: 'Windows TCP/UDP stack tuning', group: 'Hardware & network', impact: 'HIGH', optIn: false, desc: 'Tunes ECN, timestamps, and UDP offload parameters for consistent competitive packet delivery.', undo: 'Resets Windows TCP/UDP global netsh parameters to defaults.' },
  { id: 'game_qos_dscp', name: 'Game traffic QoS priority (DSCP 46)', group: 'Hardware & network', impact: 'MED', optIn: false, desc: 'Tags competitive game executables with Expedited Forwarding (DSCP 46) for router prioritization.', undo: 'Removes BareFrame Policy-based QoS rules.' },
  { id: 'bandwidth_spike_guard', name: 'Background bandwidth spike guard', group: 'Hardware & network', impact: 'MED', optIn: false, desc: 'Disables P2P Windows Update uploads and metered background sync bursts during matches.', undo: 'Restores default Delivery Optimization settings.' },
  { id: 'nvme_storage', name: 'NVMe & disk latency optimization', group: 'Hardware & network', impact: 'MED', optIn: false, desc: 'Disables NTFS last-access timestamp writes and 8.3 legacy filename creation on SSDs.', undo: 'Restores stock NTFS last-access and 8.3 settings.' },
  { id: 'audio_mmcss_lowlat', name: 'Low-latency audio scheduling', group: 'Hardware & network', impact: 'MED', optIn: false, desc: 'Tunes MMCSS Pro Audio thread scheduling for cleaner audio DPC latency.', undo: 'Restores default MMCSS Audio task parameters.' },
  { id: 'audio_apo_disable', name: 'Disable Windows audio enhancements', group: 'Hardware & network', impact: 'MED', optIn: false, desc: 'Disables Windows SysFx audio processing objects on playback endpoints to cut audio DPC overhead.', undo: 'Re-enables default Windows Audio Enhancements.' },

  // Game & graphics (15)
  { id: 'gpu_msi', name: 'GPU MSI interrupt mode', group: 'Game & graphics', impact: 'HIGH', optIn: false, desc: 'Ensures Message Signaled Interrupts (MSI) and High interrupt priority on your GPU PCIe device.', undo: 'Removes custom GPU Affinity Policy DevicePriority override.' },
  { id: 'gpu_high_perf_pin', name: 'High-performance GPU binding', group: 'Game & graphics', impact: 'HIGH', optIn: false, desc: 'Pins installed competitive games to your discrete GPU in Windows Graphics Preferences.', undo: 'Removes BareFrame GpuPreference pins from DirectX UserGpuPreferences.' },
  { id: 'hags_flip_model', name: 'DirectX flip-model optimization', group: 'Game & graphics', impact: 'HIGH', optIn: false, desc: 'Enables SwapEffectUpgradeEnable=1 for lower latency presentation in windowed/borderless DX11/DX12.', undo: 'Removes SwapEffectUpgradeEnable override.' },
  { id: 'dxgkrnl_frame_latency', name: 'DirectX kernel latency tolerance', group: 'Game & graphics', impact: 'MED', optIn: false, desc: 'Tightens dxgkrnl power transition latency tolerances for steadier 1% low frametimes.', undo: 'Deletes GraphicsDrivers\\Power latency overrides.' },
  { id: 'user_gaming', name: 'Windows Game Mode & visual clutter off', group: 'Game & graphics', impact: 'HIGH', optIn: false, desc: 'Enables Windows Game Mode, disables background UWP apps and desktop transparency overhead.', undo: 'Re-enables background UWP apps, transparency, and Game Bar defaults.' },
  { id: 'game_config', name: 'Game-specific display config polish', group: 'Game & graphics', impact: 'MED', optIn: false, desc: 'Applies safe fullscreen & low-latency flags for your selected competitive game profile.', undo: 'Preserves untouched original backups in Documents\\BareFrame\\backups\\.' },
  { id: 'nvidia_shadowplay', name: 'Disable NVIDIA telemetry & replay overhead', group: 'Game & graphics', impact: 'HIGH', optIn: false, desc: 'Sets NvTelemetryContainer to Manual and flags active NVIDIA Overlay / Instant Replay capture.', undo: 'Restores NvTelemetryContainer startup to Manual.' },
  { id: 'nvidia_app_filters', name: 'Disable NVIDIA App background telemetry', group: 'Game & graphics', impact: 'MED', optIn: false, desc: 'Disables NvTmRep, NvTmMon, and NvProfileUpdater background tasks.', undo: 'Re-enables NVIDIA telemetry scheduled tasks.' },
  { id: 'nvidia_shader_cache', name: 'Unlimited NVIDIA shader cache', group: 'Game & graphics', impact: 'MED', optIn: false, desc: 'Raises DirectX shader cache limit so maps and skins stop recompiling mid-match.', undo: 'Removes custom ShaderCacheSize overrides.' },
  { id: 'vrr_autohdr_opt', name: 'VRR optimize & AutoHDR off', group: 'Game & graphics', impact: 'MED', optIn: false, desc: 'Enables Variable Refresh Rate optimization and disables AutoHDR post-processing overhead.', undo: 'Removes VRROptimizeEnable and AutoHDREnable overrides.' },
  { id: 'game_focus_dnd', name: 'Fullscreen focus & background capture off', group: 'Game & graphics', impact: 'MED', optIn: false, desc: 'Disables Game Bar background clip buffering (HistoricalCaptureEnabled=0) and suppresses toast popups.', undo: 'Restores default GameDVR capture and notification settings.' },
  { id: 'gamedvr_policy_off', name: 'Game DVR machine policy lock', group: 'Game & graphics', impact: 'HIGH', optIn: false, desc: 'Locks AllowGameDVR=0 via Group Policy so Windows updates cannot silently re-enable clip capture.', undo: 'Removes AllowGameDVR machine policy override.' },
  { id: 'amd_ulps_off', name: 'Disable AMD GPU ULPS deep sleep', group: 'Game & graphics', impact: 'MED', optIn: false, desc: 'Disables AMD Ultra-Low Power State (EnableUlps=0) on AMD GPUs. Safely skipped on NVIDIA/Intel.', undo: 'Restores EnableUlps=1 on AMD display adapter keys.' },
  { id: 'mpo_toggle', name: 'Disable Multiplane Overlay (MPO)', group: 'Game & graphics', impact: 'MED', optIn: true, desc: 'Optional fix for multi-monitor alt-tab flicker or DWM stutter on certain GPU drivers.', undo: 'Deletes OverlayTestMode from Dwm registry key.' },
  { id: 'nvidia_pstate', name: 'Lock NVIDIA GPU P0 clock state', group: 'Game & graphics', impact: 'MED', optIn: true, desc: 'Optional: disables dynamic idle GPU downclocking (increases idle power draw).', undo: 'Removes DisableDynamicPstate to restore normal idle clocks.' },

  // Windows debloat (6)
  { id: 'edge_webview_bloat', name: 'Disable Edge startup boost & background mode', group: 'Windows debloat', impact: 'LOW', optIn: false, desc: 'Stops Microsoft Edge from pre-loading browser processes in the background at boot.', undo: 'Removes Edge StartupBoostEnabled and BackgroundModeEnabled policies.' },
  { id: 'win11_ai_widgets', name: 'Disable Win11 Widgets & News bloat', group: 'Windows debloat', impact: 'LOW', optIn: false, desc: 'Turns off Windows Widgets, News & Interests, and Search Box web suggestions.', undo: 'Removes Widgets, Copilot, and News policy overrides.' },
  { id: 'app_hw_accel_guard', name: 'Disable Discord & Spotify GPU acceleration', group: 'Windows debloat', impact: 'MED', optIn: false, desc: 'Turns off hardware acceleration in Discord and Spotify so background Electron windows stop competing for GPU queues.', undo: 'Re-enables hardware acceleration in Discord and Spotify configs.' },
  { id: 'bg_maintenance_off', name: 'Pause automatic background maintenance', group: 'Windows debloat', impact: 'MED', optIn: false, desc: 'Sets MaintenanceDisabled=1 so scheduled Windows maintenance stops triggering disk/CPU spikes mid-match.', undo: 'Removes MaintenanceDisabled=1 override.' },
  { id: 'extra_services', name: 'Disable unused legacy Windows services', group: 'Windows debloat', impact: 'LOW', optIn: true, desc: 'Optional: sets MapsBroker, RetailDemo, Fax, and wisvc to Disabled.', undo: 'Sets MapsBroker, lfsvc, RetailDemo, Fax, and wisvc back to Manual.' },
  { id: 'search_indexing_off', name: 'Disable Windows Search indexing (WSearch)', group: 'Windows debloat', impact: 'MED', optIn: true, desc: 'Optional: stops WSearch background disk/CPU indexing (makes File Explorer search slower).', undo: 'Sets WSearch back to Automatic and restarts it.' },

  // Memory & security (3)
  { id: 'memory_services', name: 'Memory Compression, SysMain & Telemetry', group: 'Memory & security', impact: 'MED', optIn: false, desc: 'Disables Memory Compression (>=16 GB RAM), SysMain, DiagTrack, WerSvc, and CEIP telemetry tasks.', undo: 'Re-enables Memory Compression, SysMain, DiagTrack, WerSvc, and CEIP tasks.' },
  { id: 'defender_exclusions', name: 'Windows Defender game folder exclusions', group: 'Memory & security', impact: 'MED', optIn: false, desc: 'Adds installed game directories to Defender exclusions so real-time scanning stops stuttering asset loads.', undo: 'Removes BareFrame folder exclusions via Remove-MpPreference.' },
  { id: 'baremetal_vbs', name: 'Turn off Memory Integrity (VBS / HVCI)', group: 'Memory & security', impact: 'HIGH', optIn: true, desc: 'Optional: disables VBS hypervisor overhead for CPU-bound FPS while keeping TPM 2.0 and Secure Boot enabled.', undo: 'Re-enables VBS, HVCI, and hypervisorlaunchtype=auto.' },
];

const VCT_REGIONS = {
  Americas: [
    ['Sentinels', 'johnqt, OXY, brawk, canezerra, keiko'],
    ['NRG', 'Ethan, mada, skuba, eeiu, zekken'],
    ['G2 Esports', 'kiNgg, trent, leaf, Sato, HYUNMIN'],
    ['100 Thieves', 'Asuna, Cryocells, bang, vora, Timotino'],
    ['Cloud9', 'FireBallOps, alym, GLYPH, Derrek, nightz'],
    ['Leviatán', 'Neon, blowz, spikeziN, erde, lukxo'],
    ['LOUD', 'tkzin, DaviH, cortezia, artzin, basic'],
    ['KRÜ Esports', 'Darker, Shyy, raised, benG, david'],
    ['MIBR', 'Verno, Mazino, tex, nzr, xenom'],
    ['Evil Geniuses', 'C0M, supamen, dgzin, bao, Okeanos'],
    ['ENVY', 'Paincakes, Xeppaa, ion, v1c, exa'],
    ['2Game Esports', 'Zanatsu, frz, gobera, prozin, lz'],
  ],
  EMEA: [
    ['Fnatic', 'valyn, kaajak, Cloud, marteen, Minny'],
    ['Team Heretics', 'benjyfishy, RieNs, chloric, hiro, Jamelinho213'],
    ['Team Liquid', 'nAts, kamo, Kicks, GSR, Kachoww'],
    ['Team Vitality', 'Jamppi, Chronicle, Sayonara, PROFEK, jawgemo'],
    ['BBL Esports', 'Lar0k, Loita, Rosé, oroni, ComeBack'],
    ['FUT Esports', 'aspas, Wo0t, yetujey, batujnax, hezacoil'],
    ['Karmine Corp', 'SUYGETSU, N4RRATE, avez, dos9, LewN'],
    ['Gentle Mates', 'Boaster, Alfajer, Ruxic, Magnum, kozzy'],
    ['NAVI', 'Shao, Zyppan, ardiis, ExiT, sociablEE'],
    ['GIANTX', 'Fit1nho, Redgar, hoody, purp0, westside'],
    ['Movistar KOI', 'sheydos, grubinho, flyuh, Filu, soulcas'],
    ['Apeks', 'MOLSI, AvovA, hype, kajetan, governor'],
  ],
  Pacific: [
    ['Paper Rex', 'f0rsakeN, something, invy, PatMen, Primmie'],
    ['Gen.G', 't3xture, Karon, MaKo, Dambi, Ray'],
    ['T1', 'TenZ, crashies, stax, BuZz, iZu'],
    ['DRX', 'BeYN, Flashback, free1ng, Flicker, Estrella'],
    ['ZETA DIVISION', 'Absol, yatsuka, eKo, SyouTa, KEN'],
    ['DetonatioN FocusMe', 'gyen, Minty, popogachi, Suggest, Lakia'],
    ['Rex Regum Qeon', 'monyet, xffero, Jemkin, autumn, xavi8k'],
    ['Team Secret', 'JessieVash, BerserX, Sylvan, naTz, STYRON'],
    ['FULL SENSE', 'killua, JitboyS, seph1roth, Leviathan, Crws'],
    ['Nongshim RedForce', 'Rb, Xross, UdoTan, Francis, Ivy'],
    ['VARREL', 'Ash, Foxy9, Jinboong, RaxcaL, XuNa'],
    ['Global Esports', 'Kr1stal, Deryeon, Lightningfast, polvi, BlaZek1ng'],
  ],
  China: [
    ['EDward Gaming', 'Rossy, iamgrq, yosemite, S1Mon, Jieni7'],
    ['Xi Lai Gaming', 'ZmjjKK, d4v41, happywei, WsLeo, steady'],
    ['Trace Esports', 'CHICHOO, nobody, Kai, LuoK1ng, Biank'],
    ['Bilibili Gaming', 'whzy, Smoggy, alvinboy, knight, Levius'],
    ['JD Gaming', 'jkuro, Yuicaw, zhe, BerLIN, glacier'],
    ['All Gamers', 'Jinggg, Spring, f4ngeer, K1ra, Shr1mp'],
    ['TYLOO', 'SiuFatBB, splash, slowly, Sharks, sunfloweR'],
    ['Weibo Gaming', 'BABYBAY, Razziss, Erv, Yoyo, Lysoar'],
    ['Dragon Ranger Gaming', 'Life, Flex1n, SpiritZ1, Verse, vo0kashu'],
    ['Nova Esports', 'cb, swagzor, qiutiaN, Ezeir, GuanG'],
    ['FunPlus Phoenix', 'AAAAY, coconut, Xlele, 77even, Setrod'],
    ['Titan Esports Club', 'Abo, Dynamite, B1ack, TvirusLuke, Haodong'],
  ],
};

function esc(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

/* 0. Multi-Page Tab Switcher (Home | App preview | Tweaks | FAQ | Sign up) */
let homeRevealTimers = [];
let homeRevealDone = false;
function triggerHomeBentoReveal(force = false) {
  if (homeRevealDone && !force) return;
  homeRevealTimers.forEach((id) => clearTimeout(id));
  homeRevealTimers = [];
  const grid = document.getElementById('home-bento-grid');
  if (!grid) return;
  const row1 = grid.querySelectorAll('[data-bento-row="1"]');
  const row2 = grid.querySelectorAll('[data-bento-row="2"]');
  row1.forEach((c) => c.classList.remove('is-revealed'));
  row2.forEach((c) => c.classList.remove('is-revealed'));
  homeRevealTimers.push(setTimeout(() => {
    row1.forEach((c) => c.classList.add('is-revealed'));
  }, 1000));
  homeRevealTimers.push(setTimeout(() => {
    row2.forEach((c) => c.classList.add('is-revealed'));
    homeRevealDone = true;
  }, 1480));
}

function switchSitePage(pageId, pushHash = true) {
  const valid = ['home', 'preview', 'tweaks', 'faq', 'account'];
  const target = valid.includes(pageId) ? pageId : 'home';
  document.querySelectorAll('[data-page-tab]').forEach((btn) => {
    const on = btn.dataset.pageTab === target;
    btn.classList.toggle('active', on);
    btn.setAttribute('aria-selected', on ? 'true' : 'false');
  });
  document.querySelectorAll('[data-site-page]').forEach((sec) => {
    sec.classList.toggle('active', sec.dataset.sitePage === target);
  });
  if (target === 'home') triggerHomeBentoReveal();
  if (pushHash) {
    try { history.replaceState(null, '', `#${target}`); } catch {}
  }
  window.scrollTo({ top: 0, behavior: 'smooth' });
}

document.querySelectorAll('[data-page-tab]').forEach((btn) => {
  btn.addEventListener('click', () => switchSitePage(btn.dataset.pageTab));
});
document.querySelectorAll('[data-page-link]').forEach((el) => {
  el.addEventListener('click', (e) => {
    e.preventDefault();
    switchSitePage(el.dataset.pageLink);
  });
});
const initHash = (location.hash || '').replace('#', '').toLowerCase();
if (initHash && ['home', 'preview', 'tweaks', 'faq', 'account'].includes(initHash)) {
  switchSitePage(initHash, false);
} else {
  triggerHomeBentoReveal();
}

/* 1. Interactive App Preview Tabs */
document.querySelectorAll('[data-sim-tab]').forEach((btn) => {
  btn.addEventListener('click', () => {
    const target = btn.dataset.simTab;
    document.querySelectorAll('[data-sim-tab]').forEach((b) => b.classList.toggle('active', b === btn));
    document.querySelectorAll('[data-sim-pane]').forEach((p) => p.classList.toggle('active', p.dataset.simPane === target));
  });
});

/* 2. Smooth Continuous Target FPS Slider — always tweens on release to nearest of top 20 retail Hz */
const SIM_FPS_STOPS = [60, 75, 90, 100, 120, 144, 165, 175, 180, 200, 240, 280, 300, 360, 400, 480, 500, 540, 600, 720];
let detectedVisitorHz = 0;

let simFpsTweenRaf = 0;
function nearestVisitorFps(rawVal) {
  let v = Math.round(Number(rawVal));
  if (!Number.isFinite(v)) v = 240;
  v = Math.max(60, Math.min(720, v));
  let nearest = SIM_FPS_STOPS[0];
  let bestDist = Infinity;
  for (const stop of SIM_FPS_STOPS) {
    const d = Math.abs(v - stop);
    if (d < bestDist) { bestDist = d; nearest = stop; }
  }
  return nearest;
}

const simSlider = document.getElementById('sim-fps-slider');
function updateSimFps(rawVal) {
  let num = Number(rawVal);
  if (!Number.isFinite(num)) num = 240;
  num = Math.max(60, Math.min(720, num));
  const fps = Math.round(num);
  const pct = (((num - 60) / (720 - 60)) * 100).toFixed(2);
  if (simSlider) {
    simSlider.value = String(fps);
    simSlider.style.setProperty('--pct', `${pct}%`);
  }
  const valEl = document.getElementById('sim-fps-val');
  const hintEl = document.getElementById('sim-fps-hint');
  const pillEl = document.getElementById('sim-fps-cap-pill');
  const recEl = document.getElementById('sim-rec-preset');
  const recPreset = fps >= 240 ? 'Performance' : fps >= 144 ? 'Balanced' : 'Visual';
  if (valEl) valEl.textContent = `${fps} FPS`;
  if (pillEl) pillEl.textContent = `Set ${fps} FPS cap`;
  if (recEl) recEl.textContent = recPreset;
  if (hintEl) {
    hintEl.textContent = detectedVisitorHz > 0
      ? `Your display: ~${detectedVisitorHz} Hz · Recommended preset: ${recPreset}`
      : `Recommended preset: ${recPreset} (auto-detects your monitor in the app)`;
  }
}

function detectVisitorDisplay() {
  const dpr = window.devicePixelRatio || 1;
  const w = Math.round((window.screen?.width || 1920) * dpr);
  const h = Math.round((window.screen?.height || 1080) * dpr);
  const dispEl = document.getElementById('sim-user-display');
  if (dispEl) dispEl.textContent = `${w}×${h}`;

  let frames = 0;
  let start = 0;
  function step(ts) {
    if (!start) start = ts;
    frames++;
    const elapsed = ts - start;
    if (elapsed < 450 && frames < 120) {
      requestAnimationFrame(step);
      return;
    }
    const rawHz = (frames / elapsed) * 1000;
    const common = [60, 75, 100, 120, 144, 165, 180, 240, 360, 480];
    let best = 60;
    let bestDiff = Infinity;
    for (const c of common) {
      const d = Math.abs(rawHz - c);
      if (d < bestDiff) { bestDiff = d; best = c; }
    }
    detectedVisitorHz = best;
    if (dispEl) dispEl.textContent = `${w}×${h} · ~${best} Hz`;
    updateSimFps(best, false);
  }
  if (typeof requestAnimationFrame === 'function') {
    requestAnimationFrame(step);
  }
}

function tweenSimFpsOnRelease(fromVal) {
  if (simFpsTweenRaf) cancelAnimationFrame(simFpsTweenRaf);
  const start = Math.max(60, Math.min(720, Number(fromVal) || 240));
  const target = nearestVisitorFps(start);
  if (Math.abs(target - start) < 0.5) { updateSimFps(target); return; }
  const t0 = performance.now();
  const dur = 240;
  const tick = (now) => {
    const p = Math.min(1, (now - t0) / dur);
    updateSimFps(start + (target - start) * (1 - Math.pow(1 - p, 3)));
    simFpsTweenRaf = p < 1 ? requestAnimationFrame(tick) : 0;
  };
  simFpsTweenRaf = requestAnimationFrame(tick);
}

if (simSlider) {
  simSlider.addEventListener('input', (e) => {
    if (simFpsTweenRaf) { cancelAnimationFrame(simFpsTweenRaf); simFpsTweenRaf = 0; }
    updateSimFps(e.target.value);
  });
  simSlider.addEventListener('change', (e) => tweenSimFpsOnRelease(e.target.value));
  updateSimFps(240);
  detectVisitorDisplay();
}

/* 2b. Before / After Interactive Preview Toggle (starts unoptimized at 42%) */
function setPreviewBeforeAfter(isAfter) {
  const beforeBtn = document.getElementById('sim-mode-before');
  const afterBtn = document.getElementById('sim-mode-after');
  const arc = document.getElementById('sim-gauge-arc');
  const num = document.getElementById('sim-score-num');
  const verdict = document.getElementById('sim-verdict');
  const sub = document.getElementById('sim-score-sub');
  const cta = document.getElementById('sim-home-cta-pill');
  const navScore = document.getElementById('sim-nav-score');
  const navTweaks = document.getElementById('sim-nav-tweaks');

  if (beforeBtn) {
    beforeBtn.classList.toggle('active', !isAfter);
    beforeBtn.setAttribute('aria-selected', String(!isAfter));
  }
  if (afterBtn) {
    afterBtn.classList.toggle('active', isAfter);
    afterBtn.setAttribute('aria-selected', String(isAfter));
  }
  const score = isAfter ? 100 : 42;
  const dashTotal = 314.16;
  if (arc) arc.setAttribute('stroke-dashoffset', (dashTotal * (1 - score / 100)).toFixed(2));
  if (num) num.textContent = String(score);
  if (verdict) verdict.textContent = isAfter ? 'Optimized' : 'Room to improve';
  if (sub) sub.textContent = isAfter ? 'All 40 recommended active' : '17 of 40 recommended active';
  if (navScore) navScore.textContent = `${score}%`;
  if (navTweaks) navTweaks.textContent = isAfter ? '40/40' : '17/40';
  if (cta) {
    cta.textContent = isAfter ? 'All recommended active' : 'Apply recommended';
    cta.className = isAfter ? 'pill-done-glow' : 'pill-improve-glow';
  }
}

document.getElementById('sim-mode-before')?.addEventListener('click', () => setPreviewBeforeAfter(false));
document.getElementById('sim-mode-after')?.addEventListener('click', () => setPreviewBeforeAfter(true));
document.getElementById('sim-home-cta-pill')?.addEventListener('click', () => setPreviewBeforeAfter(true));
setPreviewBeforeAfter(false);

/* 3. Interactive VCT Regions inside Preview */
function renderSimRegion(region) {
  const grid = document.getElementById('sim-teams-mini');
  if (!grid) return;
  const teams = VCT_REGIONS[region] || [];
  grid.innerHTML = teams
    .slice(0, 6)
    .map(
      ([name, roster]) => `
      <div class="sim-row">
        <div>
          <div><strong>${esc(name)}</strong></div>
          <div class="sim-team-roster">${esc(roster)}</div>
        </div>
        <span class="pill-done-glow">5 pros</span>
      </div>`
    )
    .join('');
}
document.querySelectorAll('[data-sim-region]').forEach((btn) => {
  btn.addEventListener('click', () => {
    document.querySelectorAll('[data-sim-region]').forEach((b) => b.classList.toggle('active', b === btn));
    renderSimRegion(btn.dataset.simRegion);
  });
});
renderSimRegion('Americas');

/* 4. Interactive 45-Optimization Explorer */
let activeGroup = 'ALL';
let searchTerm = '';

function renderFilterBar() {
  const bar = document.getElementById('tweak-filter-bar');
  if (!bar) return;
  bar.innerHTML = TWEAK_GROUPS.map((g) => {
    const count = g === 'ALL' ? TWEAKS.length : TWEAKS.filter((t) => t.group === g).length;
    const label = g === 'ALL' ? `All (${count})` : `${g} (${count})`;
    return `<button type="button" class="filter-chip ${g === activeGroup ? 'active' : ''}" data-group="${esc(g)}">${esc(label)}</button>`;
  }).join('');

  bar.querySelectorAll('.filter-chip').forEach((btn) => {
    btn.addEventListener('click', () => {
      activeGroup = btn.dataset.group;
      renderFilterBar();
      renderTweaks();
    });
  });
}

function renderTweaks() {
  const grid = document.getElementById('tweak-explorer-grid');
  const countEl = document.getElementById('explorer-count');
  if (!grid) return;
  const q = searchTerm.trim().toLowerCase();
  const list = TWEAKS.filter((t) => {
    if (activeGroup !== 'ALL' && t.group !== activeGroup) return false;
    if (!q) return true;
    return `${t.name} ${t.group} ${t.desc} ${t.undo}`.toLowerCase().includes(q);
  });

  if (countEl) countEl.textContent = `${list.length} tweak${list.length === 1 ? '' : 's'}`;
  grid.innerHTML = list
    .map(
      (t) => `
      <article class="tweak-card">
        <div class="tweak-top">
          <div>
            <div class="tweak-name">${esc(t.name)}</div>
            <div class="tweak-group">${esc(t.group)}</div>
          </div>
          <span class="${t.optIn ? 'pill-neutral' : t.impact === 'HIGH' ? 'pill-improve-glow' : 'pill-done-glow'}">
            ${t.optIn ? 'Optional' : t.impact}
          </span>
        </div>
        <p class="tweak-desc">${esc(t.desc)}</p>
        <details class="tweak-undo">
          <summary>Undo behavior</summary>
          <p>${esc(t.undo)}</p>
        </details>
      </article>`
    )
    .join('');
}

const searchEl = document.getElementById('tweak-search');
if (searchEl) {
  searchEl.addEventListener('input', (e) => {
    searchTerm = e.target.value;
    renderTweaks();
  });
}
renderFilterBar();
renderTweaks();

/* 5. Sync Latest Release Version & Size from GitHub API */
function applyVersion(ver, sizeBytes) {
  const clean = String(ver || APP_VERSION).replace(/^v/i, '');
  document.querySelectorAll('[data-bf-version]').forEach((el) => {
    el.textContent = `v${clean}`;
  });
  if (sizeBytes && Number.isFinite(sizeBytes)) {
    const mb = (sizeBytes / (1024 * 1024)).toFixed(1);
    document.querySelectorAll('[data-bf-size]').forEach((el) => {
      el.textContent = `~${mb} MB installer`;
    });
  }
}

applyVersion(APP_VERSION);
fetch('https://api.github.com/repos/BareFrame/BareFrame/releases/latest')
  .then((r) => (r.ok ? r.json() : null))
  .then((rel) => {
    if (!rel || !rel.tag_name) return;
    const setupAsset = (rel.assets || []).find((a) => /setup\.exe$/i.test(a.name || ''));
    applyVersion(rel.tag_name, setupAsset ? setupAsset.size : null);
  })
  .catch(() => {});

/* 6. Website Sign Up / Sign In + Email Verification + Portable BF1 Sync */
(function initWebAccount() {
  const auth = window.BareFrameAuth;
  const form = document.getElementById('web-auth-form');
  if (!auth || !form) return;

  let mode = 'signup';
  let pendingVerify = false;

  const $ = (id) => document.getElementById(id);

  function setAlert(msg, isOk = false) {
    const el = $('web-auth-alert');
    if (!el) return;
    if (!msg) {
      el.classList.add('hidden');
      el.textContent = '';
      return;
    }
    el.textContent = msg;
    el.className = `auth-alert ${isOk ? 'is-ok' : ''}`.trim();
  }

  function resetVerify() {
    pendingVerify = false;
    $('web-verify-field')?.classList.add('hidden');
    if ($('web-verify-code')) $('web-verify-code').value = '';
    if ($('web-verify-hint')) $('web-verify-hint').textContent = '';
  }

  function setMode(next) {
    mode = next === 'signin' ? 'signin' : 'signup';
    const isSignup = mode === 'signup';
    resetVerify();
    $('web-tab-signup')?.classList.toggle('active', isSignup);
    $('web-tab-signup')?.setAttribute('aria-selected', String(isSignup));
    $('web-tab-signin')?.classList.toggle('active', !isSignup);
    $('web-tab-signin')?.setAttribute('aria-selected', String(!isSignup));
    $('web-name-field')?.classList.toggle('hidden', !isSignup);
    $('web-pw-meter')?.classList.toggle('hidden', !isSignup);
    $('web-password')?.setAttribute('autocomplete', isSignup ? 'new-password' : 'current-password');
    if ($('web-auth-submit')) {
      $('web-auth-submit').textContent = isSignup ? 'Send verification code' : 'Sign in';
    }
    setAlert('');
  }

  function renderWebAuth() {
    const summary = auth.getSessionSummary();
    const isCloud = auth.isSupabaseConfigured();
    if ($('web-auth-engine-badge')) {
      $('web-auth-engine-badge').textContent = isCloud ? 'Supabase Cloud TLS' : 'AES-256-GCM Vault';
    }
    $('web-auth-guest')?.classList.toggle('hidden', summary.signedIn);
    $('web-auth-signedin')?.classList.toggle('hidden', !summary.signedIn);
    const navTab = $('nav-account-tab');
    if (navTab) navTab.textContent = summary.signedIn ? 'Account' : 'Sign up';

    if (summary.signedIn && summary.user) {
      const name = summary.user.displayName || summary.user.email || 'Account';
      if ($('web-account-avatar')) $('web-account-avatar').textContent = name.slice(0, 2).toUpperCase();
      if ($('web-account-name')) $('web-account-name').textContent = name;
      if ($('web-account-email')) $('web-account-email').textContent = summary.user.email;
    }
  }

  $('web-tab-signup')?.addEventListener('click', () => setMode('signup'));
  $('web-tab-signin')?.addEventListener('click', () => setMode('signin'));

  $('web-toggle-pw')?.addEventListener('click', () => {
    const inp = $('web-password');
    if (!inp) return;
    const show = inp.type === 'password';
    inp.type = show ? 'text' : 'password';
    $('web-toggle-pw').textContent = show ? 'Hide' : 'Show';
  });

  $('web-password')?.addEventListener('input', () => {
    const res = auth.evaluatePassword($('web-password').value || '');
    if ($('web-pw-label')) $('web-pw-label').textContent = res.label;
    for (let i = 1; i <= 4; i++) {
      const bar = $(`web-pw-bar-${i}`);
      if (bar) bar.className = `pw-bar ${i <= res.score ? `level-${res.score}` : ''}`.trim();
    }
  });

  $('web-resend-verify')?.addEventListener('click', () => {
    try {
      const v = auth.requestEmailVerification($('web-email').value);
      if ($('web-verify-hint')) {
        $('web-verify-hint').textContent = `Verification code for ${v.email}: ${v.code} (valid 10 min)`;
      }
      setAlert(`Fresh 6-digit verification code sent for ${v.email}.`, true);
    } catch (err) {
      setAlert(err.message || 'Enter a valid email first.');
    }
  });

  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const btn = $('web-auth-submit');
    if (btn) btn.disabled = true;
    setAlert('');
    try {
      const email = $('web-email').value;
      const password = $('web-password').value;
      if (mode === 'signup') {
        const isCloud = auth.isSupabaseConfigured();
        if (!isCloud && !pendingVerify) {
          const pwCheck = auth.evaluatePassword(password);
          if (!pwCheck.valid) throw new Error(pwCheck.reason);
          const v = auth.requestEmailVerification(email);
          pendingVerify = true;
          $('web-verify-field')?.classList.remove('hidden');
          if ($('web-verify-hint')) {
            $('web-verify-hint').textContent = `Verification code for ${v.email}: ${v.code} (valid 10 min)`;
          }
          if (btn) btn.textContent = 'Verify email & create account';
          setAlert('Enter the 6-digit verification code below to finish creating your account.', true);
          $('web-verify-code')?.focus();
          return;
        }
        if (!isCloud && pendingVerify) {
          auth.verifyEmailCode(email, $('web-verify-code')?.value || '');
        }
        const res = await auth.signUp({
          email,
          password,
          displayName: $('web-display-name')?.value || '',
        });
        $('web-password').value = '';
        resetVerify();
        if (res.confirmationRequired) {
          setAlert(res.message, true);
          setMode('signin');
        } else {
          renderWebAuth();
        }
      } else {
        await auth.signIn({ email, password });
        $('web-password').value = '';
        renderWebAuth();
      }
    } catch (err) {
      setAlert(err.message || 'Authentication failed.');
    } finally {
      if (btn) btn.disabled = false;
    }
  });

  $('web-auth-signout')?.addEventListener('click', async () => {
    await auth.signOut();
    setMode('signin');
    renderWebAuth();
  });

  function setSyncStatus(msg, isOk = false) {
    const el = $('web-sync-status');
    if (!el) return;
    el.textContent = msg;
    el.className = `auth-alert ${isOk ? 'is-ok' : ''}`.trim();
  }

  $('web-sync-export')?.addEventListener('click', async () => {
    try {
      const pass = $('web-sync-pass')?.value || '';
      const code = await auth.exportSyncCode({
        gameId: 'valorant',
        selectedTweaks: TWEAKS.filter((t) => !t.optIn).map((t) => t.id),
        gpu3dPreset: 'low',
        vbsOff: false,
      }, pass);
      if ($('web-sync-box')) $('web-sync-box').value = code;
      try { await navigator.clipboard.writeText(code); } catch {}
      setSyncStatus('Encrypted BF1. sync code generated & copied!', true);
    } catch (err) {
      setSyncStatus(err.message || 'Could not generate sync code.');
    }
  });

  $('web-sync-import')?.addEventListener('click', async () => {
    try {
      const pass = $('web-sync-pass')?.value || '';
      const code = $('web-sync-box')?.value || '';
      const preset = await auth.importSyncCode(code, pass);
      setSyncStatus(`Decrypted preset (${preset.gameId} · ${preset.selectedTweaks.length} tweaks · 3D: ${preset.gpu3dPreset || 'low'}).`, true);
    } catch (err) {
      setSyncStatus(err.message || 'Could not decrypt sync code.');
    }
  });

  setMode('signup');
  renderWebAuth();
})();
