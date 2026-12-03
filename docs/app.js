/* ==========================================================================
   BareFrame Marketing & Download Website — Client Script (Vanilla JS)
   - Single version constant (APP_VERSION) synced to all [data-bf-version]
   - 24-tweak explorer verified against src-tauri/src/tweaks.rs ("all" profile)
   - Accessible 6-group tablist, live search, mobile nav, and scroll reveal
   ========================================================================== */

const APP_VERSION = '0.2.5';

/* --------------------------------------------------------------------------
   1. Canonical 24 Tweaks (Sourced from src-tauri/src/tweaks.rs + games.rs)
      Note on baremetal_vbs: tweaks.rs defines impact="VERY HIGH" and includes
      "(+10–18% CPU FPS)" in description; normalized to HIGH and omitted the %
      claim per approved website honesty rules.
   -------------------------------------------------------------------------- */
const TWEAK_GROUPS = [
  'CPU & power',
  'Input & USB',
  'Hardware & network',
  'Game & graphics',
  'Windows debloat',
  'Memory & security',
];

const TWEAKS = [
  // ==================== 1. CPU & POWER (5) ====================
  {
    id: 'mmcss_scheduler',
    name: 'Game thread scheduling',
    group: 'CPU & power',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Sets SystemResponsiveness=0, MMCSS Games to Priority 6 / High / SFIO High, and Win32PrioritySeparation=0x26 for consistent foreground frame delivery.',
    undo: 'Restores SystemResponsiveness=20, NetworkThrottlingIndex=10, MMCSS Games Priority=2 (Medium/Normal), and Win32PrioritySeparation=2.',
  },
  {
    id: 'kernel_timer',
    name: 'System timer & power throttling',
    group: 'CPU & power',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Enables GlobalTimerResolutionRequests=1, disables Windows Power Throttling, keeps kernel pages in physical memory (>=16 GB RAM), and disables dynamic tick on desktops.',
    undo: 'Removes GlobalTimerResolutionRequests and PowerThrottlingOff, resets DisablePagingExecutive=0, and deletes the disabledynamictick boot value.',
  },
  {
    id: 'power_plan',
    name: 'High performance power plan',
    group: 'CPU & power',
    impact: 'HIGH',
    requiresReboot: false,
    optIn: false,
    description:
      'Activates Ultimate or High Performance power plan, disables processor core parking, sets Aggressive boost mode, prefers P-cores on hybrid CPUs, and disables PCIe Link State Power Management.',
    undo: 'Switches back to the Windows Balanced power plan and restores default USB selective suspend, PCIe link state, and hybrid scheduling policies.',
  },
  {
    id: 'cpu_idle_states',
    name: 'CPU C-state demotion & boost policy',
    group: 'CPU & power',
    impact: 'HIGH',
    requiresReboot: false,
    optIn: false,
    description:
      'Tunes hidden AC processor idle demotion/promotion thresholds (IDLEDEMOTE=100%, IDLEPROMOTE=100%), minimum AC processor state (100%), and boost policy (100%) on desktops so cores avoid deep C6 wake latency mid-frame while preserving thermal protection.',
    undo: 'Restores default Windows processor idle demotion/promotion thresholds (40%/60%), minimum throttle (5%), and boost policy (60%).',
  },
  {
    id: 'audio_mmcss_lowlat',
    name: 'Low-latency Pro Audio & WASAPI scheduler',
    group: 'CPU & power',
    impact: 'MED',
    requiresReboot: true,
    optIn: false,
    description:
      'Elevates Multimedia Class Scheduler Tasks\\Audio and Tasks\\Pro Audio to High scheduling category, SFIO High, and 1 ms Clock Rate (10000) to prevent WASAPI spatial-audio thread starvation and DPC audio crackle during CPU spikes.',
    undo: 'Restores default MMCSS Tasks\\Audio (Medium/Normal) and Tasks\\Pro Audio task priorities.',
  },

  // ==================== 2. INPUT & USB (5) ====================
  {
    id: 'raw_mouse_input',
    name: '1:1 linear mouse response',
    group: 'Input & USB',
    impact: 'HIGH',
    requiresReboot: false,
    optIn: false,
    description:
      'Disables Windows Enhance Pointer Precision (MouseSpeed=0, Thresholds=0) and writes exact 1:1 linear SmoothMouseX/Y curves so menus, inventory screens, and borderless games have zero OS acceleration.',
    undo: 'Restores MouseSpeed=1, MouseThreshold1=6, MouseThreshold2=10, and the stock Windows SmoothMouseXCurve / SmoothMouseYCurve binary tables.',
  },
  {
    id: 'hid_queue_size',
    name: 'Mouse & keyboard input queue',
    group: 'Input & USB',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Tightens mouclass MouseDataQueueSize and kbdclass KeyboardDataQueueSize from 100 down to 32 packets while preserving all Windows HID class driver parameters — reducing input buffer latency while staying drop-free on 1000–8000 Hz peripherals.',
    undo: 'Restores MouseDataQueueSize=100 and KeyboardDataQueueSize=100 while verifying all default mouclass and kbdclass driver parameters.',
  },
  {
    id: 'csrss_priority',
    name: 'CSRSS raw input dispatch priority',
    group: 'Input & USB',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Sets Image File Execution Options PerfOptions for csrss.exe (CpuPriorityClass=4 High, IoPriority=3 High) so the Windows Client/Server Runtime Subsystem dispatches raw WM_INPUT mouse and keyboard messages without background thread preemption.',
    undo: 'Deletes HKLM\\...\\Image File Execution Options\\csrss.exe\\PerfOptions to restore default CSRSS priority.',
  },
  {
    id: 'accessibility_hotkeys',
    name: 'Sticky & Filter key popups off',
    group: 'Input & USB',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Disables Sticky Keys (5x Shift), Filter Keys (8s R-Shift), and Toggle Keys hotkey interruptions so rapid crouch/walk inputs never minimize your game.',
    undo: 'Restores standard Windows Accessibility shortcut flags (StickyKeys=510, Keyboard Response=126, ToggleKeys=62) while preserving key-repeat timings.',
  },
  {
    id: 'usb_power',
    name: 'USB & HID power-saving',
    group: 'Input & USB',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Disables device power-saving across all USB Root Hubs, mice, and keyboards to prevent suspend-related input stutter and dropped keystrokes.',
    undo: 'Re-enables MSPower_DeviceEnable power-saving across modified USB and HID devices.',
  },

  // ==================== 3. HARDWARE & NETWORK (4) ====================
  {
    id: 'ethernet_latency',
    name: 'Ethernet low-latency mode',
    group: 'Hardware & network',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Disables Energy-Efficient Ethernet (EEE), Advanced EEE, Green Ethernet, Flow Control, and Interrupt Moderation while enabling Receive Side Scaling (RSS) on your active wired adapter.',
    undo: 'Re-enables Energy Efficient Ethernet, Advanced EEE, Green Ethernet, Interrupt Moderation, and Rx & Tx Flow Control on your wired adapter.',
  },
  {
    id: 'tcp_nodelay',
    name: "TCP Nagle's algorithm & QoS reserve",
    group: 'Hardware & network',
    impact: 'HIGH',
    requiresReboot: false,
    optIn: false,
    description:
      'Sets TcpAckFrequency=1 and TCPNoDelay=1 on active IPv4 interfaces to eliminate delayed-ACK packet bundling, sets QoS NonBestEffortLimit=0, and expands ephemeral port headroom.',
    undo: 'Removes TcpAckFrequency, TCPNoDelay, NonBestEffortLimit, MaxUserPort, and TcpTimedWaitDelay overrides.',
  },
  {
    id: 'wifi_antispike',
    name: 'Wi-Fi coalescing & MIMO power-save off',
    group: 'Hardware & network',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Disables Packet Coalescing and MIMO Power Save (SMPS) on wireless adapters to prevent periodic 40–120 ms ping spikes over Wi-Fi (safely skipped on wired-only desktops).',
    undo: 'Restores Packet Coalescing to Enabled and MIMO Power Save Mode to Auto SMPS on wireless adapters.',
  },
  {
    id: 'nvme_storage',
    name: 'NVMe MSI-X & NTFS low-latency I/O',
    group: 'Hardware & network',
    impact: 'MED',
    requiresReboot: true,
    optIn: false,
    description:
      'Enables MSI-X interrupts on PCIe NVMe controllers, disables legacy DOS 8.3 short-filename creation and NTFS encryption overhead, and verifies SSD TRIM is active for faster map & shader streaming.',
    undo: 'Restores default NTFS 8.3 short-filename behavior (fsutil 8dot3name set 2) and NTFS encryption setting (disableencryption 0).',
  },

  // ==================== 4. GAME & GRAPHICS (8) ====================
  {
    id: 'gpu_msi',
    name: 'GPU interrupt mode (MSI-X)',
    group: 'Game & graphics',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Ensures Message Signaled Interrupts (MSI-X) and High interrupt priority are enabled on your NVIDIA or AMD PCIe graphics device and audio controller.',
    undo: 'Removes the custom Affinity Policy DevicePriority override on GPU and GPU audio PCIe devices.',
  },
  {
    id: 'hags_flip_model',
    name: 'Hardware GPU scheduling & Flip Model',
    group: 'Game & graphics',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Enables Hardware-Accelerated GPU Scheduling (HwSchMode=2) and Windows DirectX Flip-Model Optimizations for Windowed Games (SwapEffectUpgradeEnable=1) for near-zero borderless latency.',
    undo: 'Removes the SwapEffectUpgradeEnable=1 token from DirectXUserGlobalSettings while preserving other DirectX user preferences.',
  },
  {
    id: 'dxgkrnl_frame_latency',
    name: 'DirectX kernel (dxgkrnl) latency tolerance',
    group: 'Game & graphics',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Configures dxgkrnl GraphicsDrivers\\Power transition tolerances (MonitorLatencyTolerance=1, D3TransitionLatency=1, LatencyToleranceIdle=1) and TdrDelay=10 so GPU PCIe links and render engines avoid deep mid-match sleep transitions.',
    undo: 'Deletes GraphicsDrivers\\Power latency tolerance overrides and TdrDelay to restore stock dxgkrnl power transitions.',
  },
  {
    id: 'user_gaming',
    name: 'Game Mode & CPU/I/O priority (All games)',
    group: 'Game & graphics',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Enables Windows Game Mode, disables Xbox Game Bar background capture and background UWP apps, disables desktop transparency/window animations, and sets High CPU & I/O priority for 7 game executables.',
    undo: 'Re-enables background UWP apps, Game Bar DVR defaults, desktop transparency and window animations, and deletes IFEO PerfOptions keys.',
  },
  {
    id: 'game_config',
    name: 'Global game profile',
    group: 'Game & graphics',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Skips individual .ini file edits and applies Windows Game Mode, Game Bar Capture Off, and High process priority across supported titles.',
    undo: 'Requires no .ini rollback in Global mode; for per-game profiles, original .ini / videoconfig backups are saved in Documents\\BareFrame\\backups\\ and AppCompat flags are removed.',
  },
  {
    id: 'nvidia_shadowplay',
    name: 'NVIDIA Instant Replay & telemetry',
    group: 'Game & graphics',
    impact: 'HIGH',
    requiresReboot: false,
    optIn: false,
    description:
      'Disables NVIDIA ShadowPlay / Instant Replay background capture flags (RecEnabled & DwmDvrEnabledV1) and stops NvTelemetryContainer if present.',
    undo: 'Restores NvTelemetryContainer startup to Manual; Instant Replay can be toggled back on anytime in NVIDIA App (Alt+Z).',
  },
  {
    id: 'mpo_toggle',
    name: 'Disable Multiplane Overlay (MPO)',
    group: 'Game & graphics',
    impact: 'MED',
    requiresReboot: true,
    optIn: true,
    description:
      'Sets DWM OverlayTestMode=5 to eliminate multi-monitor mixed-refresh micro-stutters, alt-tab black screens, and Chromium hardware-acceleration flicker.',
    undo: 'Deletes OverlayTestMode from HKLM\\SOFTWARE\\Microsoft\\Windows\\Dwm to restore default Windows Multiplane Overlay.',
  },
  {
    id: 'nvidia_pstate',
    name: 'Lock NVIDIA boost clock (P-State 0)',
    group: 'Game & graphics',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: true,
    description:
      'Sets DisableDynamicPstate=1 on your NVIDIA adapter so CPU-bound esports titles (VALORANT, CS2) never downclock the GPU mid-round. Increases desktop idle GPU power by ~10–20W until reverted.',
    undo: 'Removes DisableDynamicPstate from the display class key to restore normal dynamic idle GPU clocking.',
  },

  // ==================== 5. WINDOWS DEBLOAT (3) ====================
  {
    id: 'edge_webview_bloat',
    name: 'Stop Edge background respawn',
    group: 'Windows debloat',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Disables Microsoft Edge Startup Boost and Background Mode policies so Edge stops silently pre-loading 6–10 renderer processes in RAM after closing.',
    undo: 'Removes StartupBoostEnabled and BackgroundModeEnabled policy values under HKLM and HKCU.',
  },
  {
    id: 'win11_ai_widgets',
    name: 'Copilot, Recall, Widgets & Bing Start off',
    group: 'Windows debloat',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Disables Windows Copilot, Windows AI Recall snapshots, Taskbar News/Widgets WebView2 daemon, Start Menu Bing web search HTTP stalls, and silent suggested app installs.',
    undo: 'Removes TurnOffWindowsCopilot, DisableAIDataAnalysis, AllowNewsAndInterests, and DisableSearchBoxSuggestions policy overrides.',
  },
  {
    id: 'extra_services',
    name: 'Trim idle Windows services',
    group: 'Windows debloat',
    impact: 'LOW',
    requiresReboot: false,
    optIn: true,
    description:
      'Disables unused background services (Downloaded Maps Manager, Geolocation, Retail Demo, Fax, and Windows Insider) without touching Xbox Auth, Bluetooth, Audio, Printing, or Anti-Cheat.',
    undo: 'Sets MapsBroker, lfsvc, RetailDemo, Fax, and wisvc back to Manual startup.',
  },

  // ==================== 6. MEMORY & SECURITY (3) ====================
  {
    id: 'memory_services',
    name: 'Memory & background services',
    group: 'Memory & security',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Disables Memory Compression (>=16 GB RAM), sets SysMain/DiagTrack/WerSvc to Disabled, pauses CEIP scheduled tasks, turns off Delivery Optimization P2P, and reduces NTFS last-access writes.',
    undo: 'Re-enables Memory Compression, restores SysMain & DiagTrack (Automatic) and WerSvc (Manual), re-enables CEIP tasks, and resets Delivery Optimization & NTFS defaults.',
  },
  {
    id: 'defender_exclusions',
    name: 'Windows Security exclusions (All games)',
    group: 'Memory & security',
    impact: 'MED',
    requiresReboot: false,
    optIn: false,
    description:
      'Adds Detected game installation folders to Windows Security real-time protection exclusions to prevent mid-session shader compilation stalls.',
    undo: 'Removes BareFrame game folder exclusions via Remove-MpPreference.',
  },
  {
    id: 'baremetal_vbs',
    name: 'Memory Integrity (VBS)',
    group: 'Memory & security',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: true,
    description:
      'Disables Windows Virtualization-Based Security (VBS), Memory Integrity (HVCI), and Hyper-V launch. Leaves TPM 2.0 & Secure Boot ON. Disables WSL2/Hyper-V until reverted.',
    undo: 'Sets EnableVirtualizationBasedSecurity=1, HVCI Enabled=1, and bcdedit hypervisorlaunchtype=auto (restart required).',
  },
];

/* --------------------------------------------------------------------------
   2. Sync Single Version Constant
   -------------------------------------------------------------------------- */
function syncVersionLabels() {
  const formatted = `v${APP_VERSION}`;
  document.querySelectorAll('[data-bf-version]').forEach((el) => {
    el.textContent = formatted;
  });
  const jsonLdEl = document.getElementById('app-jsonld');
  if (jsonLdEl && jsonLdEl.textContent) {
    try {
      const schema = JSON.parse(jsonLdEl.textContent);
      if (schema.softwareVersion !== APP_VERSION) {
        schema.softwareVersion = APP_VERSION;
        jsonLdEl.textContent = JSON.stringify(schema);
      }
    } catch {
      // Leave static JSON-LD intact if parsing fails
    }
  }
}

/* --------------------------------------------------------------------------
   3. Accessible Mobile Navigation Drawer
   -------------------------------------------------------------------------- */
function initMobileNav() {
  const toggleBtn = document.getElementById('mobile-menu-btn');
  const drawer = document.getElementById('mobile-drawer');
  if (!toggleBtn || !drawer) return;

  const closeDrawer = () => {
    drawer.classList.remove('is-open');
    toggleBtn.setAttribute('aria-expanded', 'false');
  };

  toggleBtn.addEventListener('click', () => {
    const willOpen = !drawer.classList.contains('is-open');
    drawer.classList.toggle('is-open', willOpen);
    toggleBtn.setAttribute('aria-expanded', String(willOpen));
  });

  drawer.querySelectorAll('a').forEach((link) => {
    link.addEventListener('click', closeDrawer);
  });

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && drawer.classList.contains('is-open')) {
      closeDrawer();
      toggleBtn.focus();
    }
  });
}

/* --------------------------------------------------------------------------
   4. Interactive 24-Tweak Explorer (6 Tabs + Search + Optional Filter)
   -------------------------------------------------------------------------- */
function initTweakExplorer() {
  const tablistEl = document.getElementById('tweak-tablist');
  const tabpanelEl = document.getElementById('tweak-tabpanel');
  const gridEl = document.getElementById('tweaks-grid');
  const searchInput = document.getElementById('tweak-search-input');
  const showAllBtn = document.getElementById('tweak-show-all-btn');
  const optOnlyBtn = document.getElementById('tweak-opt-only-btn');
  const statusEl = document.getElementById('tweak-status-count');

  if (!tablistEl || !gridEl || !searchInput || !showAllBtn || !optOnlyBtn || !statusEl) {
    return;
  }

  let activeGroup = TWEAK_GROUPS[0];
  let showAllGroups = false;
  let optionalOnly = false;
  let searchQuery = '';

  const tabButtons = TWEAK_GROUPS.map((group, idx) => {
    const count = TWEAKS.filter((t) => t.group === group).length;
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'group-tab';
    btn.id = `tweak-tab-${idx}`;
    btn.setAttribute('role', 'tab');
    btn.dataset.group = group;

    const labelSpan = document.createElement('span');
    labelSpan.textContent = group;

    const countSpan = document.createElement('span');
    countSpan.className = 'group-tab-count tabular';
    countSpan.textContent = String(count);

    btn.append(labelSpan, countSpan);
    btn.addEventListener('click', () => {
      activeGroup = group;
      showAllGroups = false;
      renderExplorer();
    });

    tablistEl.appendChild(btn);
    return btn;
  });

  tablistEl.addEventListener('keydown', (e) => {
    const currentIdx = tabButtons.findIndex((b) => b === document.activeElement);
    if (currentIdx === -1) return;

    let nextIdx = null;
    if (e.key === 'ArrowRight') nextIdx = (currentIdx + 1) % tabButtons.length;
    else if (e.key === 'ArrowLeft') nextIdx = (currentIdx - 1 + tabButtons.length) % tabButtons.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = tabButtons.length - 1;

    if (nextIdx !== null) {
      e.preventDefault();
      activeGroup = TWEAK_GROUPS[nextIdx];
      showAllGroups = false;
      renderExplorer();
      tabButtons[nextIdx].focus();
    }
  });

  searchInput.addEventListener('input', () => {
    searchQuery = searchInput.value.trim().toLowerCase();
    renderExplorer();
  });

  showAllBtn.addEventListener('click', () => {
    showAllGroups = !showAllGroups;
    renderExplorer();
  });

  optOnlyBtn.addEventListener('click', () => {
    optionalOnly = !optionalOnly;
    if (optionalOnly) showAllGroups = true;
    renderExplorer();
  });

  function createBadge(text, cls) {
    const span = document.createElement('span');
    span.className = `tweak-badge ${cls}`;
    span.textContent = text;
    return span;
  }

  function renderExplorer() {
    const globalFilterActive = showAllGroups || searchQuery.length > 0 || optionalOnly;

    tabButtons.forEach((btn, idx) => {
      const isSelected = !globalFilterActive && btn.dataset.group === activeGroup;
      btn.setAttribute('aria-selected', String(isSelected));
      btn.tabIndex = isSelected || (globalFilterActive && idx === 0) ? 0 : -1;
      if (isSelected && tabpanelEl) {
        tabpanelEl.setAttribute('aria-labelledby', btn.id);
      }
    });

    if (globalFilterActive && tabpanelEl) {
      tabpanelEl.removeAttribute('aria-labelledby');
      tabpanelEl.setAttribute('aria-label', 'Filtered tweaks across all categories');
    } else if (tabpanelEl) {
      tabpanelEl.removeAttribute('aria-label');
    }

    showAllBtn.setAttribute('aria-pressed', String(showAllGroups));
    optOnlyBtn.setAttribute('aria-pressed', String(optionalOnly));

    const filtered = TWEAKS.filter((t) => {
      if (!globalFilterActive && t.group !== activeGroup) return false;
      if (optionalOnly && !t.optIn) return false;
      if (searchQuery) {
        const haystack = `${t.name} ${t.group} ${t.description} ${t.undo} ${t.impact}`.toLowerCase();
        if (!haystack.includes(searchQuery)) return false;
      }
      return true;
    });

    statusEl.textContent = `Showing ${filtered.length} of ${TWEAKS.length} tweaks`;
    gridEl.replaceChildren();

    if (filtered.length === 0) {
      const empty = document.createElement('p');
      empty.className = 'explorer-empty';
      empty.textContent = 'No tweaks match that search. Clear the filter or try another keyword.';
      gridEl.appendChild(empty);
      return;
    }

    const fragment = document.createDocumentFragment();
    for (const t of filtered) {
      const card = document.createElement('article');
      card.className = t.optIn ? 'tweak-card tweak-card-opt' : 'tweak-card';

      const topWrap = document.createElement('div');

      const head = document.createElement('div');
      head.className = 'tweak-card-head';

      const title = document.createElement('h3');
      title.className = 'tweak-title';
      title.textContent = t.name;

      const badges = document.createElement('div');
      badges.className = 'tweak-badges';

      const impactClass =
        t.impact === 'HIGH' ? 'impact-high' : t.impact === 'MED' ? 'impact-med' : 'impact-low';
      badges.appendChild(createBadge(t.impact, impactClass));
      badges.appendChild(
        createBadge(t.optIn ? 'Optional' : 'Default', t.optIn ? 'badge-opt' : 'badge-default')
      );
      badges.appendChild(
        createBadge(t.requiresReboot ? 'Restart required' : 'Instant', 'badge-reboot')
      );

      head.append(title, badges);

      const desc = document.createElement('p');
      desc.className = 'tweak-desc';
      desc.textContent = t.description;

      topWrap.append(head, desc);

      const undo = document.createElement('p');
      undo.className = 'tweak-undo';
      const undoStrong = document.createElement('strong');
      undoStrong.textContent = 'Undo: ';
      undo.append(undoStrong, document.createTextNode(t.undo));

      card.append(topWrap, undo);
      fragment.appendChild(card);
    }

    gridEl.appendChild(fragment);
  }

  renderExplorer();
}

/* --------------------------------------------------------------------------
   5. Scroll-Reveal Motion & Active Navigation Section Spy
   -------------------------------------------------------------------------- */
function initScrollMotionAndNavSpy() {
  if (!('IntersectionObserver' in window)) return;

  const reducedMotion =
    window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const sections = [...document.querySelectorAll('.section')];
  if (!reducedMotion && sections.length > 0) {
    document.documentElement.classList.add('js-motion');
    const vh = window.innerHeight || 800;

    const revealObserver = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add('is-visible');
            revealObserver.unobserve(entry.target);
          }
        }
      },
      { threshold: 0.06, rootMargin: '0px 0px -32px 0px' }
    );

    for (const sec of sections) {
      const rect = sec.getBoundingClientRect();
      if (rect.top < vh * 0.95) {
        sec.classList.add('section-reveal', 'is-visible');
      } else {
        sec.classList.add('section-reveal');
        revealObserver.observe(sec);
      }
    }
  }

  // Active nav highlight for sticky desktop navigation
  const navLinks = [...document.querySelectorAll('.primary-nav .nav-link[href^="#"]')];
  if (navLinks.length > 0) {
    const linkById = new Map(
      navLinks.map((a) => [a.getAttribute('href').slice(1), a])
    );

    const spyObserver = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            const active = linkById.get(entry.target.id) || null;
            navLinks.forEach((l) => l.classList.toggle('is-active', l === active));
          }
        }
      },
      { rootMargin: '-25% 0px -55% 0px' }
    );

    for (const id of ['top', ...linkById.keys(), 'download']) {
      const target = document.getElementById(id);
      if (target) spyObserver.observe(target);
    }
  }
}

function initHeaderAccountState() {
  if (!window.BareFrameAuth) return;
  const syncLinks = () => {
    const summary = window.BareFrameAuth.getSessionSummary();
    document.querySelectorAll('[data-bf-auth-link]').forEach((el) => {
      if (summary.signedIn && summary.user) {
        const label = summary.user.displayName || summary.user.email || 'Account';
        el.textContent = label.length > 16 ? `${label.slice(0, 15)}…` : label;
        el.classList.add('is-signed-in');
      } else {
        el.textContent = 'Sign in';
        el.classList.remove('is-signed-in');
      }
    });
  };
  syncLinks();
  window.BareFrameAuth.onChange(syncLinks);
}

window.BAREFRAME_TWEAKS = Object.freeze(TWEAKS);
window.BAREFRAME_VERSION = APP_VERSION;

syncVersionLabels();
initMobileNav();
initTweakExplorer();
initScrollMotionAndNavSpy();
initHeaderAccountState();
