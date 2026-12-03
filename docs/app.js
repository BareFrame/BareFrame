/* ==========================================================================
   BareFrame Marketing & Download Website — Client Script (Vanilla JS)
   - Single version constant (APP_VERSION) synced to all [data-bf-version]
   - 24-tweak explorer verified against src-tauri/src/tweaks.rs ("all" profile)
   - Accessible 6-group tablist, live search, mobile nav, and scroll reveal
   ========================================================================== */

const APP_VERSION = '0.2.5';

/* --------------------------------------------------------------------------
   1. Canonical 28 Tweaks (Sourced from src-tauri/src/tweaks.rs + games.rs)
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
  // ==================== 1. CPU & POWER (4) ====================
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
    id: 'cpu_cstates',
    name: 'CPU C-state demotion & boost policy',
    group: 'CPU & power',
    impact: 'HIGH',
    requiresReboot: false,
    optIn: false,
    description:
      'Eliminates desktop CPU idle sleep wake latency by disabling C-state idle demotion/promotion and tightening boost/EPP latency thresholds (laptops keep battery-safe idle policy).',
    undo: 'Restores default Windows processor idle demotion/promotion thresholds and balanced EPP power policy.',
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
      'Sets High CPU & I/O priority for csrss.exe (Windows Raw Input & HID dispatch host) so mouse and keyboard packets are never queued behind background tasks during heavy CPU load.',
    undo: 'Deletes the csrss.exe Image File Execution Options PerfOptions priority overrides.',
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

  // ==================== 3. HARDWARE & NETWORK (5) ====================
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
    id: 'udp_network_buffers',
    name: 'UDP / AFD socket buffers & RSS',
    group: 'Hardware & network',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Tunes Windows Ancillary Function Driver (AFD) fast-send datagram thresholds and UDP send/receive socket buffers alongside Receive Side Scaling (RSS) to stabilize 128-tick multiplayer packet delivery.',
    undo: 'Removes custom AFD FastSendDatagramThreshold and buffer overrides to restore stock Windows socket defaults.',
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
    id: 'dxgkrnl_latency',
    name: 'DirectX kernel (dxgkrnl) latency tolerance',
    group: 'Game & graphics',
    impact: 'HIGH',
    requiresReboot: true,
    optIn: false,
    description:
      'Sets tight DirectX Graphics Kernel (dxgkrnl) latency tolerance thresholds and disables GPU driver power-down idle stalls so frame pacing stays consistent through heavy utility executes.',
    undo: 'Deletes custom GraphicsDrivers LatencyTolerance overrides to restore stock Windows dxgkrnl defaults.',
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
   4. Interactive 28-Tweak Explorer (6 Tabs + Search + '/' Shortcut + Filters)
   -------------------------------------------------------------------------- */
function initTweakExplorer() {
  const tablistEl = document.getElementById('tweak-tablist');
  const tabpanelEl = document.getElementById('tweak-tabpanel');
  const gridEl = document.getElementById('tweaks-grid');
  const searchInput = document.getElementById('tweak-search-input');
  const showAllBtn = document.getElementById('tweak-show-all-btn');
  const instantOnlyBtn = document.getElementById('tweak-instant-only-btn');
  const optOnlyBtn = document.getElementById('tweak-opt-only-btn');
  const statusEl = document.getElementById('tweak-status-count');

  if (!tablistEl || !gridEl || !searchInput || !showAllBtn || !optOnlyBtn || !statusEl) {
    return;
  }

  let activeGroup = TWEAK_GROUPS[0];
  let showAllGroups = false;
  let instantOnly = false;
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

  // Power-user keyboard shortcut: press '/' anywhere to search tweaks, 'Esc' to clear
  document.addEventListener('keydown', (e) => {
    const tag = (document.activeElement && document.activeElement.tagName) || '';
    if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey && tag !== 'INPUT' && tag !== 'TEXTAREA') {
      e.preventDefault();
      searchInput.scrollIntoView({ behavior: 'smooth', block: 'center' });
      searchInput.focus();
    } else if (e.key === 'Escape' && document.activeElement === searchInput && searchInput.value) {
      searchInput.value = '';
      searchQuery = '';
      renderExplorer();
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

  if (instantOnlyBtn) {
    instantOnlyBtn.addEventListener('click', () => {
      instantOnly = !instantOnly;
      if (instantOnly) showAllGroups = true;
      renderExplorer();
    });
  }

  optOnlyBtn.addEventListener('click', () => {
    optionalOnly = !optionalOnly;
    if (optionalOnly) showAllGroups = true;
    renderExplorer();
  });

  function resetFilters() {
    searchInput.value = '';
    searchQuery = '';
    showAllGroups = false;
    instantOnly = false;
    optionalOnly = false;
    renderExplorer();
  }

  function createBadge(text, cls) {
    const span = document.createElement('span');
    span.className = `tweak-badge ${cls}`;
    span.textContent = text;
    return span;
  }

  function renderExplorer() {
    const globalFilterActive = showAllGroups || searchQuery.length > 0 || optionalOnly || instantOnly;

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
    if (instantOnlyBtn) instantOnlyBtn.setAttribute('aria-pressed', String(instantOnly));
    optOnlyBtn.setAttribute('aria-pressed', String(optionalOnly));

    const filtered = TWEAKS.filter((t) => {
      if (!globalFilterActive && t.group !== activeGroup) return false;
      if (optionalOnly && !t.optIn) return false;
      if (instantOnly && t.requiresReboot) return false;
      if (searchQuery) {
        const haystack = `${t.name} ${t.group} ${t.description} ${t.undo} ${t.impact}`.toLowerCase();
        if (!haystack.includes(searchQuery)) return false;
      }
      return true;
    });

    statusEl.textContent = `Showing ${filtered.length} of ${TWEAKS.length} tweaks`;
    gridEl.replaceChildren();

    if (filtered.length === 0) {
      const wrap = document.createElement('div');
      wrap.className = 'explorer-empty';
      const msg = document.createElement('p');
      msg.textContent = 'No tweaks match that filter. Try another keyword or reset filters.';
      const resetBtn = document.createElement('button');
      resetBtn.type = 'button';
      resetBtn.className = 'btn btn-secondary btn-sm';
      resetBtn.textContent = 'Reset filters';
      resetBtn.addEventListener('click', resetFilters);
      wrap.append(msg, resetBtn);
      gridEl.appendChild(wrap);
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
   5. Interactive Hero App Mockup (Clickable Tabs & Live Toggles)
   -------------------------------------------------------------------------- */
function initInteractiveMockup() {
  const mockup = document.getElementById('hero-mockup');
  if (!mockup) return;

  const tabs = [...mockup.querySelectorAll('[data-mockup-tab]')];
  const panes = [...mockup.querySelectorAll('[data-mockup-pane]')];

  tabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      const target = tab.dataset.mockupTab;
      tabs.forEach((t) => {
        const active = t === tab;
        t.classList.toggle('is-active', active);
        t.setAttribute('aria-selected', String(active));
      });
      panes.forEach((p) => {
        p.classList.toggle('is-active', p.dataset.mockupPane === target);
      });
    });
  });

  const toggleRows = [...mockup.querySelectorAll('[data-mockup-toggle]')];
  const countLabel = document.getElementById('mockup-count-label');
  if (toggleRows.length && countLabel) {
    const updateCount = () => {
      // Base 21 other defaults + live state of the 3 default rows & 1 optional row shown
      let defaultsOn = 21;
      let optOn = 0;
      toggleRows.forEach((row, idx) => {
        const isOn = row.getAttribute('aria-pressed') === 'true';
        if (idx < 3) {
          if (isOn) defaultsOn++;
        } else if (isOn) {
          optOn++;
        }
      });
      countLabel.textContent = optOn > 0
        ? `${defaultsOn} default · ${optOn} optional on`
        : `${defaultsOn} default · 4 optional off`;
    };

    toggleRows.forEach((row) => {
      row.addEventListener('click', () => {
        const next = row.getAttribute('aria-pressed') !== 'true';
        row.setAttribute('aria-pressed', String(next));
        const sw = row.querySelector('.mockup-switch');
        if (sw) sw.classList.toggle('is-on', next);
        updateCount();
      });
    });
  }
}

/* --------------------------------------------------------------------------
   6. Interactive Game Profile Inspector (#compatibility)
   -------------------------------------------------------------------------- */
function initGameInspector() {
  const buttons = [...document.querySelectorAll('[data-game-preview]')];
  const titleEl = document.getElementById('gi-title');
  const fileEl = document.getElementById('gi-file');
  const descEl = document.getElementById('gi-desc');
  const tagsEl = document.getElementById('gi-tags');
  if (!buttons.length || !titleEl || !fileEl || !descEl || !tagsEl) return;

  const GAME_INFO = {
    valorant: {
      title: 'VALORANT — In-Game Settings Profile',
      file: 'GameUserSettings.ini',
      desc: 'Vanguard-safe local INI config editor with 4 presets (Competitive Pro, Balanced Esports, Clarity Focus, Stock) covering exclusive fullscreen, V-Sync off, multithreaded rendering, shadows, textures, and anti-aliasing — automatically backed up before every write.',
      tags: ['Competitive Pro', 'Balanced Esports', 'Clarity Focus', 'Vanguard-safe INI'],
    },
    cs2: {
      title: 'Counter-Strike 2 — In-Game Settings Profile',
      file: 'cs2_video.txt (Source 2 KeyValues)',
      desc: 'Native Valve KeyValues parser that tunes NVIDIA Reflex (Enabled + Boost), keeps High Global Shadow Quality for corner info, configures MSAA & FidelityFX, and saves a persistent pre-BareFrame backup for 1-click restore.',
      tags: ['Reflex On + Boost', 'High Corner Shadows', 'Source 2 KeyValues', '1-click Restore'],
    },
    fortnite: {
      title: 'Fortnite — In-Game Settings Profile',
      file: 'GameUserSettings.ini (UE5)',
      desc: 'Configures Unreal Engine 5 Performance Mode / DX12, disables Lumen & Nanite overhead in Competitive Pro, sets View Distance & Textures cleanly, and backs up your original Fortnite config automatically.',
      tags: ['UE5 Performance Mode', 'Low Latency', 'View Distance Tuning', 'Auto-Backup'],
    },
    apex: {
      title: 'Apex Legends — In-Game Settings Profile',
      file: 'videoconfig.txt (Respawn Source)',
      desc: 'Edits Apex videoconfig.txt cleanly in Rust to disable dynamic shadows/ragdolls/volumetric lighting, tune texture streaming budget and model detail, and preserve your custom resolution & sensitivity.',
      tags: ['Zero Shadow Stutter', 'VRAM Streaming Budget', 'Source KeyValues', 'Auto-Backup'],
    },
    r6: {
      title: 'Rainbow Six Siege — In-Game Settings Profile',
      file: 'GameSettings.ini (AnvilNext)',
      desc: 'Tunes AnvilNext display mode, Reflex, LOD Quality (kept High for competitive sightlines), Shadow Quality (Medium for dynamic player shadows), and anti-aliasing — with automatic backup before patching.',
      tags: ['High LOD Sightlines', 'Medium Dynamic Shadows', 'AnvilNext INI', 'Auto-Backup'],
    },
  };

  buttons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.dataset.gamePreview;
      const info = GAME_INFO[key];
      if (!info) return;
      buttons.forEach((b) => {
        const sel = b === btn;
        b.classList.toggle('is-selected', sel);
        b.setAttribute('aria-pressed', String(sel));
      });
      titleEl.textContent = info.title;
      fileEl.textContent = info.file;
      descEl.textContent = info.desc;
      tagsEl.replaceChildren();
      info.tags.forEach((t) => {
        const chip = document.createElement('span');
        chip.className = 'chip';
        chip.textContent = t;
        tagsEl.appendChild(chip);
      });
    });
  });
}

/* --------------------------------------------------------------------------
   7. OS-Aware Download Badge & One-Click SHA-256 Copy
   -------------------------------------------------------------------------- */
function initDownloadHelpers() {
  const osPill = document.getElementById('os-detect-pill');
  if (osPill) {
    const ua = navigator.userAgent || '';
    const isWin = /Windows/i.test(ua);
    const isMobile = /Android|iPhone|iPad|iPod/i.test(ua);
    if (isWin) {
      osPill.textContent = 'Detected: Windows 64-bit — ready to download and run';
      osPill.classList.add('is-win');
    } else if (isMobile) {
      osPill.textContent = 'Viewing on mobile — BareFrame is a 64-bit Windows 10/11 desktop app';
      osPill.classList.add('is-other');
    } else {
      osPill.textContent = 'Non-Windows OS detected — save the .exe to transfer to your Windows 10/11 PC';
      osPill.classList.add('is-other');
    }
  }

  const copyBtn = document.getElementById('btn-copy-sha256');
  const cmdEl = document.getElementById('sha256-cmd');
  if (copyBtn && cmdEl) {
    copyBtn.addEventListener('click', async () => {
      const text = cmdEl.textContent.trim();
      try {
        await navigator.clipboard.writeText(text);
        const orig = copyBtn.textContent;
        copyBtn.textContent = 'Copied!';
        setTimeout(() => {
          copyBtn.textContent = orig;
        }, 1800);
      } catch {
        // Fallback selection
        const range = document.createRange();
        range.selectNodeContents(cmdEl);
        const sel = window.getSelection();
        if (sel) {
          sel.removeAllRanges();
          sel.addRange(range);
        }
      }
    });
  }
}

/* --------------------------------------------------------------------------
   8. Live GitHub Release Metadata Hydration (Version, File Sizes & Stars)
   -------------------------------------------------------------------------- */
function hydrateLiveGitHubRelease() {
  const fmtMB = (bytes) => `${(bytes / (1024 * 1024)).toFixed(1)} MB`;

  fetch('https://api.github.com/repos/BareFrame/BareFrame/releases/latest', {
    headers: { Accept: 'application/vnd.github+json' },
  })
    .then((r) => (r.ok ? r.json() : null))
    .then((rel) => {
      if (!rel || !rel.tag_name) return;
      const ver = String(rel.tag_name).replace(/^v/i, '');
      const formatted = `v${ver}`;
      document.querySelectorAll('[data-bf-version]').forEach((el) => {
        el.textContent = formatted;
      });
      if (rel.published_at) {
        const d = new Date(rel.published_at);
        const dateEl = document.getElementById('hero-release-date');
        if (dateEl && !Number.isNaN(d.getTime())) {
          dateEl.textContent = ` · Updated ${d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' })}`;
        }
      }
      if (Array.isArray(rel.assets)) {
        const setup = rel.assets.find((a) => /setup\.exe$/i.test(a.name));
        const portable = rel.assets.find((a) => /portable\.exe$/i.test(a.name));
        if (setup && setup.size) {
          const mb = fmtMB(setup.size);
          document.querySelectorAll('[data-bf-size], [data-bf-installer-size]').forEach((el) => {
            el.textContent = mb;
          });
        }
        if (portable && portable.size) {
          const mb = fmtMB(portable.size);
          document.querySelectorAll('[data-bf-portable-size]').forEach((el) => {
            el.textContent = `${mb} single-file executable`;
          });
        }
      }
    })
    .catch(() => {
      // Static fallbacks remain intact if offline or rate-limited
    });

  fetch('https://api.github.com/repos/BareFrame/BareFrame', {
    headers: { Accept: 'application/vnd.github+json' },
  })
    .then((r) => (r.ok ? r.json() : null))
    .then((repo) => {
      const badge = document.getElementById('gh-stars-badge');
      if (badge && repo && typeof repo.stargazers_count === 'number' && repo.stargazers_count > 0) {
        badge.textContent = ` (${repo.stargazers_count.toLocaleString()} ★)`;
      }
    })
    .catch(() => {});
}

/* --------------------------------------------------------------------------
   9. Reading Progress Bar & Back-to-Top Floating Button
   -------------------------------------------------------------------------- */
function initScrollChrome() {
  const bar = document.getElementById('read-progress-bar');
  const topBtn = document.getElementById('back-to-top');
  if (!bar && !topBtn) return;

  let ticking = false;
  const update = () => {
    ticking = false;
    const scrollTop = window.scrollY || document.documentElement.scrollTop || 0;
    const maxScroll = Math.max(1, document.documentElement.scrollHeight - window.innerHeight);
    const pct = Math.min(1, Math.max(0, scrollTop / maxScroll));
    if (bar) bar.style.transform = `scaleX(${pct.toFixed(4)})`;
    if (topBtn) topBtn.classList.toggle('is-visible', scrollTop > 560);
  };

  window.addEventListener('scroll', () => {
    if (!ticking) {
      ticking = true;
      window.requestAnimationFrame(update);
    }
  }, { passive: true });

  if (topBtn) {
    topBtn.addEventListener('click', () => {
      const reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      window.scrollTo({ top: 0, behavior: reduced ? 'auto' : 'smooth' });
    });
  }

  update();
}

/* --------------------------------------------------------------------------
   10. Scroll-Reveal Motion & Active Navigation Section Spy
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

syncVersionLabels();
initMobileNav();
initInteractiveMockup();
initTweakExplorer();
initGameInspector();
initDownloadHelpers();
hydrateLiveGitHubRelease();
initScrollChrome();
initScrollMotionAndNavSpy();
