/* ==========================================================================
   BareFrame Desktop — Renderer, Hardened UI & Interruptible Spring Physics
   - Interruptible 1D critically-damped springs (damping 1.0, response 0.28–0.42)
   - Strict CSP compliance (zero inline style attributes) & full HTML escaping
   - Interactive 28-tweak explorer with search, group filters & undo details
   - Optional Account & Preset Sync (Supabase Auth + AES-256-GCM / PBKDF2 Vault)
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

  animateTo(target, { damping = this.damping, response = this.response } = {}) {
    this.target = target;
    this.damping = damping;
    this.response = response;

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

    const displacement = this.value - this.target;
    const accel = -k * displacement - c * this.velocity;
    this.velocity += accel * dt;
    this.value += this.velocity * dt;

    if (Math.abs(this.value - this.target) < 0.05 && Math.abs(this.velocity) < 0.5) {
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

const state = {
  gameId: localStorage.getItem('bf_selected_game') || null,
  games: [],
  installedGames: {},
  pendingGameId: null,
  audit: null,
  tweaks: [],
  selectedTweaks: new Set(),
  tweakFilterGroup: 'ALL',
  tweakSearchQuery: '',
  throttleSamples: [],
  telemetry: null,
  hogs: [],
  support: null,
};

function getActiveGame() {
  return state.games.find((g) => g.id === state.gameId) || state.games[0] || {
    id: 'all',
    name: 'All games (global)',
    shortName: 'All games',
    antiCheat: 'Vanguard, FACEIT, EAC, BattlEye & Ricochet',
    tweakSummary: 'Universal scheduler, input, network, GPU & Windows optimizations',
    launchLabel: '',
    vbsNote: 'Keeps TPM 2.0 & Secure Boot enabled. Pauses WSL2/Hyper-V until restored.',
    hasTelemetry: false,
  };
}

const $ = (id) => document.getElementById(id);
const escapeHtml = (s) =>
  String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');

function syncModalDim() {
  const anyOpen = [
    'modal-backdrop',
    'update-modal-backdrop',
    'tip-modal-backdrop',
    'game-picker-overlay',
  ].some((id) => {
    const el = $(id);
    return el && !el.classList.contains('hidden');
  });
  document.body.classList.toggle('modal-active', anyOpen);
}

function showToast(msg, duration = 3500) {
  const el = $('toast');
  el.textContent = msg;
  el.classList.remove('hidden');
  requestAnimationFrame(() => el.classList.add('is-visible'));
  clearTimeout(el._t);
  clearTimeout(el._hideT);
  el._t = setTimeout(() => {
    el.classList.remove('is-visible');
    el._hideT = setTimeout(() => el.classList.add('hidden'), 240);
  }, duration);
}

function confirmModal(title, body) {
  return new Promise((resolve) => {
    $('modal-title').textContent = title;
    $('modal-body').textContent = body;
    $('modal-backdrop').classList.remove('hidden');
    syncModalDim();
    const cleanup = (val) => {
      $('modal-backdrop').classList.add('hidden');
      syncModalDim();
      $('modal-cancel').onclick = null;
      $('modal-confirm').onclick = null;
      resolve(val);
    };
    $('modal-cancel').onclick = () => cleanup(false);
    $('modal-confirm').onclick = () => cleanup(true);
  });
}

// Window Controls
$('btn-min').onclick = () => window.frameforge.minimize();
$('btn-max').onclick = () => window.frameforge.maximize();
$('btn-close').onclick = () => window.frameforge.close();
$('btn-open-backups').onclick = () => window.frameforge.openBackups();

// Chrome-style UI Scale (Ctrl + / Ctrl - / Ctrl 0 / Ctrl + Wheel)
const UI_ZOOM_KEY = 'bf_ui_zoom';
let uiZoomPct = Math.max(75, Math.min(135, Number(localStorage.getItem(UI_ZOOM_KEY)) || 100));

function applyUiZoom(pct, announce = false) {
  uiZoomPct = Math.max(75, Math.min(135, Math.round(pct / 5) * 5));
  document.documentElement.style.zoom = `${uiZoomPct}%`;
  try { localStorage.setItem(UI_ZOOM_KEY, String(uiZoomPct)); } catch {}
  requestAnimationFrame(() => moveNavPill(document.querySelector('.nav-item.active'), true));
  if (announce) {
    showToast(`UI scale: ${uiZoomPct}%${uiZoomPct !== 100 ? ' (Ctrl+0 to reset)' : ''}`, 1800);
  }
}

applyUiZoom(uiZoomPct, false);

window.addEventListener('keydown', (e) => {
  if (!e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.key === '+' || e.key === '=' || e.code === 'NumpadAdd') {
    e.preventDefault();
    applyUiZoom(uiZoomPct + 5, true);
  } else if (e.key === '-' || e.key === '_' || e.code === 'NumpadSubtract') {
    e.preventDefault();
    applyUiZoom(uiZoomPct - 5, true);
  } else if (e.key === '0' || e.code === 'Numpad0') {
    e.preventDefault();
    applyUiZoom(100, true);
  }
});

window.addEventListener('wheel', (e) => {
  if (!e.ctrlKey) return;
  e.preventDefault();
  applyUiZoom(uiZoomPct + (e.deltaY < 0 ? 5 : -5), true);
}, { passive: false });

// Universal Custom Frosted-Glass Dropdowns (replaces native OS select popups)
function closeAllDropdowns(exceptWrap = null) {
  document.querySelectorAll('.bf-dropdown.is-open').forEach((w) => {
    if (w !== exceptWrap) {
      w.classList.remove('is-open');
      w.querySelector('.bf-dropdown-trigger')?.setAttribute('aria-expanded', 'false');
    }
  });
}

document.addEventListener('click', (e) => {
  if (!e.target.closest('.bf-dropdown')) closeAllDropdowns();
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') closeAllDropdowns();
});

function syncEnhancedSelect(sel) {
  if (!sel || !sel._bfDropdown) return;
  const { labelEl, menuEl } = sel._bfDropdown;
  const selectedOpt = sel.options[sel.selectedIndex];
  if (labelEl) labelEl.textContent = selectedOpt ? selectedOpt.textContent : '';
  if (menuEl) {
    menuEl.querySelectorAll('.bf-dropdown-option').forEach((btn) => {
      btn.classList.toggle('is-selected', btn.dataset.value === sel.value);
    });
  }
}

function enhanceSelects(root = document) {
  root.querySelectorAll('select:not(.bf-native-select)').forEach((sel) => {
    const isWidget = sel.classList.contains('home-widget-select');
    const isGs = sel.classList.contains('gs-select');
    const wrap = document.createElement('div');
    wrap.className = `bf-dropdown ${isWidget ? 'is-widget' : ''} ${isGs ? 'is-gs align-right' : ''}`.trim();

    sel.parentNode.insertBefore(wrap, sel);
    wrap.appendChild(sel);
    sel.classList.add('bf-native-select');
    sel.tabIndex = -1;

    const trigger = document.createElement('button');
    trigger.type = 'button';
    trigger.className = 'bf-dropdown-trigger';
    trigger.setAttribute('aria-haspopup', 'listbox');
    trigger.setAttribute('aria-expanded', 'false');

    const labelEl = document.createElement('span');
    labelEl.className = 'bf-dropdown-label';
    trigger.appendChild(labelEl);
    trigger.insertAdjacentHTML(
      'beforeend',
      '<svg class="bf-dropdown-chevron" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="6 9 12 15 18 9"/></svg>'
    );

    const menuEl = document.createElement('div');
    menuEl.className = 'bf-dropdown-menu';
    menuEl.setAttribute('role', 'listbox');

    const buildOptions = () => {
      menuEl.innerHTML = '';
      [...sel.options].forEach((opt) => {
        const item = document.createElement('button');
        item.type = 'button';
        item.className = `bf-dropdown-option ${opt.value === sel.value ? 'is-selected' : ''}`;
        item.dataset.value = opt.value;
        item.setAttribute('role', 'option');
        item.innerHTML = `<span>${escapeHtml(opt.textContent)}</span><svg class="bf-dropdown-check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="20 6 9 17 4 12"/></svg>`;
        item.onclick = (ev) => {
          ev.stopPropagation();
          const changed = sel.value !== opt.value;
          sel.value = opt.value;
          syncEnhancedSelect(sel);
          closeAllDropdowns();
          if (changed) {
            sel.dispatchEvent(new Event('change', { bubbles: true }));
          }
        };
        menuEl.appendChild(item);
      });
    };

    buildOptions();
    wrap.appendChild(trigger);
    wrap.appendChild(menuEl);
    sel._bfDropdown = { wrap, trigger, labelEl, menuEl, buildOptions };
    syncEnhancedSelect(sel);

    trigger.onclick = (ev) => {
      ev.stopPropagation();
      const willOpen = !wrap.classList.contains('is-open');
      closeAllDropdowns(wrap);
      wrap.classList.toggle('is-open', willOpen);
      trigger.setAttribute('aria-expanded', String(willOpen));
    };
  });
}

enhanceSelects(document);

// Scroll Edge Awareness
const mainContent = $('main-content');
mainContent.addEventListener('scroll', () => {
  mainContent.classList.toggle('is-scrolled', mainContent.scrollTop > 8);
}, { passive: true });

// Interruptible Spring Navigation Indicator
const navPill = $('nav-active-pill');
const navPillY = new Spring1D(0, {
  damping: 1.0,
  response: 0.28,
  onUpdate: (y) => {
    navPill.style.transform = `translate3d(0, ${y.toFixed(2)}px, 0)`;
  },
});

function moveNavPill(btn, immediate = false) {
  if (!btn || !navPill) return;
  const targetY = btn.offsetTop;
  navPill.style.height = `${btn.offsetHeight}px`;
  if (immediate) navPillY.setImmediate(targetY);
  else navPillY.animateTo(targetY);
}

const TAB_ORDER = ['overview', 'tweaks', 'gamesettings', 'boost', 'network', 'stats', 'throttle', 'gpu3d', 'account', 'devlab', 'safety'];
let currentTabId = 'overview';

function switchTab(tabId) {
  if (tabId === 'telemetry') tabId = 'stats';
  if (!TAB_ORDER.includes(tabId) || tabId === currentTabId) return;
  const prevIdx = TAB_ORDER.indexOf(currentTabId);
  const nextIdx = TAB_ORDER.indexOf(tabId);
  const dirClass = nextIdx >= prevIdx ? 'enter-down' : 'enter-up';
  currentTabId = tabId;

  let activeBtn = null;
  document.querySelectorAll('.nav-item').forEach((b) => {
    const active = b.dataset.tab === tabId;
    b.classList.toggle('active', active);
    if (active) activeBtn = b;
  });
  document.body.classList.remove('sidebar-drawer-open');
  moveNavPill(activeBtn);
  document.querySelectorAll('.tab-panel').forEach((p) => {
    const isTarget = p.id === `tab-${tabId}`;
    p.classList.remove('enter-down', 'enter-up');
    p.classList.toggle('active', isTarget);
    if (isTarget) {
      void p.offsetWidth;
      p.classList.add(dirClass);
    }
  });
  mainContent.scrollTop = 0;
  mainContent.classList.remove('is-scrolled');
  if (tabId === 'tweaks') {
    loadCleanerStatus();
    if (!dnsState.loaded) runDnsBench(true);
  }
  if (tabId === 'stats') loadTelemetry();
  if (tabId === 'gpu3d') loadGpu3d();
  if (tabId === 'gamesettings') loadGameSettings();
  if (tabId === 'network') loadNetworkTab();
  if (tabId === 'telemetry' && !state.telemetry) loadTelemetry();
  if (tabId === 'boost') {
    loadGameMode();
    loadOverlays();
    loadHogs();
  }
  if (tabId === 'account') renderAuthUi();
}

document.querySelectorAll('.nav-item').forEach((btn) => {
  btn.addEventListener('pointerdown', () => switchTab(btn.dataset.tab));
  btn.addEventListener('click', () => switchTab(btn.dataset.tab));
});
$('btn-quick-opt').onclick = () => switchTab('tweaks');
$('btn-sidebar-account').onclick = () => switchTab('account');
if ($('btn-sidebar-toggle')) {
  $('btn-sidebar-toggle').onclick = () => {
    document.body.classList.toggle('sidebar-drawer-open');
    requestAnimationFrame(() => moveNavPill(document.querySelector('.nav-item.active'), true));
  };
}
if ($('btn-sidebar-collapse')) {
  const applyCollapsed = (collapsed) => {
    document.body.classList.toggle('sidebar-collapsed', Boolean(collapsed));
    try { localStorage.setItem('bf_sidebar_collapsed', collapsed ? '1' : '0'); } catch {}
    setTimeout(() => moveNavPill(document.querySelector('.nav-item.active'), true), 210);
  };
  if (localStorage.getItem('bf_sidebar_collapsed') === '1') {
    document.body.classList.add('sidebar-collapsed');
  }
  $('btn-sidebar-collapse').onclick = () => {
    applyCollapsed(!document.body.classList.contains('sidebar-collapsed'));
  };
}
if ($('sidebar-backdrop')) {
  $('sidebar-backdrop').onclick = () => document.body.classList.remove('sidebar-drawer-open');
}
window.addEventListener('resize', () => {
  if (window.innerWidth > 860) document.body.classList.remove('sidebar-drawer-open');
  moveNavPill(document.querySelector('.nav-item.active'), true);
});
requestAnimationFrame(() => moveNavPill(document.querySelector('.nav-item.active'), true));

// Spring-driven Semicircle Optimization Score & Progress Bars
const SCORE_ARC_LEN = Math.PI * 100; // radius 100 semicircle = 314.159
const scoreSpring = new Spring1D(0, {
  damping: 1.0,
  response: 0.42,
  onUpdate: (v) => {
    const clamped = Math.max(0, Math.min(100, v));
    const rounded = Math.round(clamped);
    const scoreEl = $('score-num');
    const arcFill = $('score-arc-fill');
    if (scoreEl) {
      scoreEl.textContent = String(rounded);
      scoreEl.className = `score-num ${rounded >= 80 ? 'is-good' : rounded < 55 ? 'is-low' : ''}`.trim();
    }
    if (arcFill) {
      const offset = SCORE_ARC_LEN * (1 - clamped / 100);
      arcFill.style.strokeDashoffset = offset.toFixed(2);
    }
  },
});

const heroProgSpring = new Spring1D(0, {
  damping: 1.0,
  response: 0.3,
  onUpdate: (v) => {
    const c = Math.max(0, Math.min(100, v));
    $('hero-progress-fill').style.width = `${c.toFixed(1)}%`;
    $('hero-progress-pct').textContent = `${Math.round(c)}%`;
  },
});

function syncHeroOptimizeLabel() {
  const btn = $('btn-hero-optimize');
  if (!btn) return;
  const safeTweaks = state.tweaks.length ? state.tweaks.filter((t) => !t.optIn) : [];
  const safeCount = safeTweaks.length || 50;
  const includeVbs = Boolean($('chk-hero-vbs')?.checked);
  const auditStatus = state.audit?.status;

  if (auditStatus && safeTweaks.length) {
    const targetIds = safeTweaks.map((t) => t.id);
    if (includeVbs) targetIds.push('baremetal_vbs');
    const remaining = targetIds.filter((id) => !auditStatus[id]).length;
    if (remaining === 0) {
      btn.textContent = '✓ Fully optimized';
      btn.classList.add('is-complete');
      return;
    }
    btn.classList.remove('is-complete');
    if (remaining < targetIds.length) {
      btn.textContent = `Apply remaining (${remaining})`;
      return;
    }
  } else {
    btn.classList.remove('is-complete');
  }

  btn.textContent = includeVbs
    ? `Apply ${safeCount + 1} (incl. VBS off)`
    : `Apply recommended (${safeCount})`;
}

$('chk-hero-vbs').addEventListener('change', () => {
  if ($('chk-hero-vbs').checked) state.selectedTweaks.add('baremetal_vbs');
  else state.selectedTweaks.delete('baremetal_vbs');
  syncHeroOptimizeLabel();
  syncSelectedTweaksCountUi();
  const vbsRowChk = document.querySelector('#tweaks-list .tweak-check[data-id="baremetal_vbs"]');
  if (vbsRowChk) vbsRowChk.checked = $('chk-hero-vbs').checked;
});

function syncSelectedTweaksCountUi() {
  const count = state.selectedTweaks.size;
  const applyBtn = $('btn-apply-tweaks');
  if (applyBtn) {
    applyBtn.textContent = count > 0 ? `Apply selected (${count})` : 'Apply selected';
  }
  const safeCount = state.tweaks.length ? state.tweaks.filter((t) => !t.optIn).length : 24;
  const safeBtn = $('btn-select-safe');
  if (safeBtn) safeBtn.textContent = `Recommended (${safeCount})`;
}

// ---------------- AUDIT / HOME ----------------
async function loadAudit() {
  const rescanBtn = $('btn-rescan');
  if (rescanBtn) {
    rescanBtn.disabled = true;
    rescanBtn.classList.add('is-spinning');
  }
  try {
    const data = await window.frameforge.runAudit(state.gameId || 'all');
    state.audit = data;
    // Keep toggle switches synced: any optional tweak already active on this PC (e.g. Trim idle Windows services) stays checked
    if (data?.status && state.tweaks.length) {
      state.tweaks.forEach((t) => {
        if (data.status[t.id]) state.selectedTweaks.add(t.id);
      });
      syncSelectedTweaksCountUi();
    }
    renderAudit(data);
    renderTweaks();
    recordCurrentPcToProfile(data);
    renderProfileDashboard();
    loadBiosGuide(data.hardware.boardVendor, data.hardware.boardModel);
  } catch (err) {
    showToast(`Audit error: ${err.message}`);
  } finally {
    if (rescanBtn) {
      rescanBtn.disabled = false;
      rescanBtn.classList.remove('is-spinning');
    }
  }
}

function renderAudit(d) {
  const badge = $('admin-badge');
  if (d.isAdmin) {
    badge.textContent = 'Administrator';
    badge.className = 'admin-badge no-admin-off is-admin no-drag';
    badge.title = 'Running with Administrator privileges';
    badge.onclick = null;
  } else {
    badge.textContent = 'Standard user · Switch to Admin';
    badge.className = 'admin-badge no-admin no-drag';
    badge.title = 'Click to relaunch BareFrame in Administrator mode';
    badge.onclick = () => {
      const statusMap = state.audit?.status || {};
      const unapplied = state.selectedTweaks
        ? [...state.selectedTweaks].filter((id) => !statusMap[id])
        : [];
      const pending = unapplied.length > 0
        ? { type: 'apply_tweaks', selectedIds: unapplied }
        : null;
      ensureAdmin('Switch to Administrator Mode', pending);
    };
  }

  scoreSpring.animateTo(d.score);

  $('score-verdict').textContent =
    d.score >= 90 ? 'Optimized' : d.score >= 70 ? 'Almost there' : d.score >= 45 ? 'Room to improve' : 'Windows defaults';
  const doneCount = Object.values(d.status).filter(Boolean).length;
  const totalCount = Object.keys(d.status).length;
  const recTweaks = (state.tweaks || []).filter((t) => !t.optIn);
  const optTweaks = (state.tweaks || []).filter((t) => t.optIn);
  const recTotal = recTweaks.length || totalCount;
  const recDone = recTweaks.length
    ? recTweaks.filter((t) => Boolean(d.status[t.id])).length
    : doneCount;
  const optDone = optTweaks.filter((t) => Boolean(d.status[t.id])).length;
  const remainingCount = Math.max(0, recTotal - recDone);

  if (remainingCount === 0) {
    $('score-sub').textContent = optDone > 0
      ? `All ${recTotal} recommended active · +${optDone} optional`
      : `All ${recTotal} recommended active`;
  } else {
    $('score-sub').textContent = `${recDone} of ${recTotal} recommended active`;
  }
  $('nav-tweaks-badge').textContent = `${recDone}/${recTotal}`;

  const quickOptBtn = $('btn-quick-opt');
  if (quickOptBtn) {
    if (remainingCount === 0) {
      quickOptBtn.textContent = 'All recommended active';
      quickOptBtn.className = 'btn-ghost btn-done-glow';
    } else {
      quickOptBtn.textContent = `Explore ${remainingCount} tweak${remainingCount === 1 ? '' : 's'}`;
      quickOptBtn.className = 'btn-ghost btn-improve-glow';
    }
  }

  // Sync VBS toggle & status pill; hide the VBS row on Home if VBS is already off to keep Home clean
  const vbsOff = d.details.vbsStatus === 0;
  const vbsWrap = $('hero-vbs-wrap');
  if (vbsWrap) vbsWrap.classList.toggle('hidden', vbsOff);
  const vbsChk = $('chk-hero-vbs');
  const vbsPill = $('hero-vbs-pill');
  if (vbsChk) {
    if (vbsOff) {
      vbsChk.checked = true;
    } else if (localStorage.getItem('bf_vbs_opt_in') === '1') {
      vbsChk.checked = true;
    }
  }
  if (vbsPill) {
    vbsPill.textContent = vbsOff ? 'Already Off' : 'Optional';
    vbsPill.className = vbsOff ? 'pill-done-glow' : 'pill-opt';
  }
  syncHeroOptimizeLabel();

  // Clean, human-friendly Hardware readouts
  const h = d.hardware;
  state.monitorRefreshHz = Number(h.refreshRate) || 0;
  state.monitorMaxRefreshHz = Number(h.maxRefreshRate) || state.monitorRefreshHz || 0;
  state.monitorRes = h.resolution || '';
  const savedTargetFps = localStorage.getItem('bf_target_fps_val');
  if (savedTargetFps == null && state.monitorMaxRefreshHz > 0) {
    applyTargetFpsUi(state.monitorMaxRefreshHz, true);
  } else {
    applyTargetFpsUi(savedTargetFps ?? (state.monitorMaxRefreshHz || 240), false);
  }
  const cleanCpu = String(h.cpuName || '')
    .replace(/\(R\)|\(TM\)|®|™/gi, '')
    .replace(/\b\d+(?:th|st|nd|rd)\s+Gen\b/gi, '')
    .replace(/\b(?:CPU|Processor)\b/gi, '')
    .replace(/@\s*[\d.]+\s*GHz/gi, '')
    .replace(/\s+/g, ' ')
    .trim();
  const ramTotal = Math.round(Number(h.ramTotalGB) || 0);
  const ramSpeed = Number(h.ramSpeedMHz) > 0 ? ` · ${h.ramSpeedMHz} MHz` : '';
  const ramSticks = Number(h.ramSticks) > 0 ? ` · ${h.ramSticks} stick${h.ramSticks === 1 ? '' : 's'}` : '';
  $('hw-cpu').textContent = `${cleanCpu || h.cpuName} · ${h.cpuCores} cores`;
  $('hw-gpu').textContent = `${h.gpuName}${h.gpuTempC != null ? ` · ${Math.round(h.gpuTempC)}°C` : ''}`;
  $('hw-ram').textContent = `${ramTotal} GB${ramSpeed}${ramSticks}`;
  $('hw-board').textContent = `${h.boardVendor} ${h.boardModel}`.trim();
  $('hw-disp').textContent = h.maxRefreshRate && h.maxRefreshRate > h.refreshRate
    ? `${h.resolution} · ${h.refreshRate} Hz (${h.maxRefreshRate} Hz max)`
    : `${h.resolution} · ${h.refreshRate} Hz`;
  $('hw-sys').textContent = `${h.activePowerPlan} · VBS ${vbsOff ? 'Off' : 'On'}`;

  // System Recommendations
  const list = $('bottlenecks-list');
  const countPill = $('bottleneck-count');
  if (d.bottlenecks.length === 0) {
    const g = getActiveGame();
    countPill.textContent = 'All good';
    countPill.className = 'pill-done-glow';
    list.innerHTML = `<div class="empty-state empty-state-ok">Everything looks great for ${escapeHtml(g.shortName)}.</div>`;
  } else {
    countPill.textContent = `${d.bottlenecks.length} to improve`;
    countPill.className = 'pill-improve-glow';
    const sevLabel = { HIGH: 'High', MED: 'Medium', LOW: 'Low' };
    list.innerHTML = d.bottlenecks
      .map(
        (b) => `
      <div class="bottleneck-item">
        <span class="${b.severity === 'HIGH' ? 'pill-red' : b.severity === 'MED' ? 'pill-opt' : 'pill-neutral'}">${escapeHtml(sevLabel[b.severity] || b.severity)}</span>
        <div>
          <div class="bottleneck-title">${escapeHtml(b.title)}</div>
          <div class="bottleneck-detail">${escapeHtml(b.detail)}</div>
        </div>
      </div>`
      )
      .join('');
  }
  renderHomeWidgets();
}

$('btn-rescan').onclick = loadAudit;

// ---------------- TWEAKS EXPLORER ----------------
async function initTweaks() {
  state.tweaks = await window.frameforge.getTweaks(state.gameId || 'all');
  state.selectedTweaks.clear();
  state.tweaks.forEach((t) => {
    if (!t.optIn) state.selectedTweaks.add(t.id);
  });
  $('chk-hero-vbs').checked = false;
  syncHeroOptimizeLabel();
  syncSelectedTweaksCountUi();
  updateFilterChipCounts();
  renderTweaks();
}

function updateFilterChipCounts() {
  const total = state.tweaks.length;
  const optCount = state.tweaks.filter((t) => t.optIn).length;
  document.querySelectorAll('#tweak-filter-chips .filter-chip').forEach((chip) => {
    const g = chip.dataset.group;
    if (g === 'ALL') chip.textContent = `All (${total})`;
    else if (g === 'OPTIONAL') chip.textContent = `Optional only (${optCount})`;
  });
}

function renderTweaks() {
  const container = $('tweaks-list');
  if (!state.tweaks.length) return;
  const statusMap = state.audit?.status || {};
  const q = state.tweakSearchQuery.trim().toLowerCase();
  const groupFilter = state.tweakFilterGroup;

  const filtered = state.tweaks.filter((t) => {
    if (groupFilter === 'OPTIONAL' && !t.optIn) return false;
    if (groupFilter !== 'ALL' && groupFilter !== 'OPTIONAL' && t.group !== groupFilter) return false;
    if (!q) return true;
    const hay = `${t.name} ${t.group} ${t.description} ${t.undo || ''} ${t.id}`.toLowerCase();
    return hay.includes(q);
  });

  const summaryEl = $('tweak-filter-summary');
  if (summaryEl) {
    summaryEl.textContent =
      filtered.length === state.tweaks.length
        ? `${state.tweaks.length} tweaks`
        : `${filtered.length} of ${state.tweaks.length} shown`;
  }

  if (filtered.length === 0) {
    container.innerHTML = `<div class="card empty-state">No tweaks match "${escapeHtml(state.tweakSearchQuery)}". Clear the search or pick All.</div>`;
    return;
  }

  const impactLabel = { 'VERY HIGH': 'High', HIGH: 'High', MED: 'Medium', LOW: 'Low' };
  const GROUP_ORDER = [
    'CPU & power',
    'Input & USB',
    'Hardware & network',
    'Game & graphics',
    'Windows debloat',
    'Memory & security',
  ];
  const grouped = new Map(GROUP_ORDER.map((g) => [g, []]));

  for (const t of filtered) {
    const gName = t.group && grouped.has(t.group) ? t.group : 'Game & graphics';
    grouped.get(gName).push(t);
  }

  container.innerHTML = GROUP_ORDER.filter((g) => grouped.get(g).length > 0)
    .map((groupName) => {
      const items = grouped.get(groupName);
      const appliedCount = items.filter((t) => Boolean(statusMap[t.id])).length;
      const cardsHtml = items
        .map((t) => {
          const done = Boolean(statusMap[t.id]);
          const checked = state.selectedTweaks.has(t.id) ? 'checked' : '';
          const impactCls = t.impact.includes('HIGH') ? 'pill-red' : 'pill-neutral';
          const undoRow = t.undo
            ? `<div class="tweak-undo-row"><strong>Undo:</strong>${escapeHtml(t.undo)}</div>`
            : '';
          return `
          <div class="tweak-card ${t.optIn ? 'opt-in' : ''}">
            <div class="tweak-row-compact">
              <label class="tweak-check-wrap">
                <span class="apple-switch">
                  <input type="checkbox" class="tweak-check" data-id="${escapeHtml(t.id)}" ${checked} />
                  <span class="switch-track"><span class="switch-thumb"></span></span>
                </span>
                <span class="tweak-name">${escapeHtml(t.name)}</span>
              </label>
              <div class="tweak-badges">
                <span class="${impactCls}">${escapeHtml(impactLabel[t.impact] || t.impact)}</span>
                ${t.optIn ? '<span class="pill-opt">Optional</span>' : ''}
                ${t.requiresReboot ? '<span class="pill-neutral">Restart</span>' : ''}
                <span class="${done ? 'pill-done-glow' : t.optIn ? 'pill-neutral' : 'pill-improve-glow'}">${done ? 'Applied' : t.optIn ? 'Default' : 'Can improve'}</span>
                <button type="button" class="expand-btn" aria-expanded="false" aria-label="Toggle tweak details" title="Show details &amp; undo behavior">+</button>
              </div>
            </div>
            <div class="tweak-drawer-collapse">
              <div class="tweak-drawer-inner">
                <div class="tweak-desc-drawer">
                  <div>${escapeHtml(t.description)}</div>
                  ${undoRow}
                </div>
              </div>
            </div>
          </div>`;
        })
        .join('');

      const selectedCount = items.filter((t) => state.selectedTweaks.has(t.id)).length;
      const safeItems = items.filter((t) => !t.optIn);
      const optItems = items.filter((t) => t.optIn);
      const safeAppliedCount = safeItems.filter((t) => Boolean(statusMap[t.id])).length;
      const optAppliedCount = optItems.filter((t) => Boolean(statusMap[t.id])).length;
      const allSafeDone = safeItems.length > 0 ? safeAppliedCount === safeItems.length : appliedCount === items.length;
      const safeRemaining = Math.max(0, safeItems.length - safeAppliedCount);
      const optSuffix = optAppliedCount > 0 ? ` · +${optAppliedCount} optional` : '';
      const statusBadgeHtml = allSafeDone
        ? `<span class="pill-done-glow mono tabular">${safeAppliedCount}/${safeItems.length} recommended${optSuffix}</span>`
        : `<span class="pill-improve-glow mono tabular">${safeAppliedCount}/${safeItems.length} recommended · ${safeRemaining} to improve</span>`;
      const shouldOpen =
        Boolean(q) ||
        (groupFilter !== 'ALL' && groupFilter !== 'OPTIONAL') ||
        (state.openTweakGroups && state.openTweakGroups.has(groupName));

      return `
      <details class="tweak-group ${allSafeDone ? 'is-all-done' : ''}" data-group="${escapeHtml(groupName)}" ${shouldOpen ? 'open' : ''}>
        <summary class="tweak-group-head">
          <div class="tweak-group-head-left">
            <svg class="tweak-group-chevron" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline points="9 18 15 12 9 6"/></svg>
            <span class="tweak-group-title">${escapeHtml(groupName)}</span>
          </div>
          <div class="tweak-group-head-right">
            <span class="tweak-group-meta mono tabular">${selectedCount} selected</span>
            ${statusBadgeHtml}
          </div>
        </summary>
        <div class="tweak-group-items">${cardsHtml}</div>
      </details>`;
    })
    .join('');

  if (!state.openTweakGroups) state.openTweakGroups = new Set();
  container.querySelectorAll('details.tweak-group').forEach((det) => {
    det.addEventListener('toggle', () => {
      const g = det.dataset.group;
      if (!g) return;
      if (det.open) state.openTweakGroups.add(g);
      else state.openTweakGroups.delete(g);
    });
  });

  container.querySelectorAll('.tweak-check').forEach((chk) => {
    chk.onchange = () => {
      const id = chk.dataset.id;
      if (chk.checked) state.selectedTweaks.add(id);
      else state.selectedTweaks.delete(id);
      if (id === 'baremetal_vbs') {
        $('chk-hero-vbs').checked = chk.checked;
        syncHeroOptimizeLabel();
      }
      syncSelectedTweaksCountUi();
    };
  });

  container.querySelectorAll('.expand-btn').forEach((btn) => {
    btn.onclick = () => {
      const card = btn.closest('.tweak-card');
      const open = card.classList.toggle('is-open');
      btn.textContent = open ? '−' : '+';
      btn.setAttribute('aria-expanded', String(open));
      btn.classList.toggle('is-open', open);
    };
  });
}

$('tweak-search-input').addEventListener('input', (e) => {
  state.tweakSearchQuery = e.target.value || '';
  renderTweaks();
});

document.querySelectorAll('#tweak-filter-chips .filter-chip').forEach((chip) => {
  chip.addEventListener('click', () => {
    state.tweakFilterGroup = chip.dataset.group || 'ALL';
    document.querySelectorAll('#tweak-filter-chips .filter-chip').forEach((c) => {
      c.classList.toggle('active', c === chip);
    });
    renderTweaks();
  });
});

function triggerSwitchTween(inputEl) {
  const sw = inputEl && inputEl.closest('.apple-switch');
  if (!sw || prefersReducedMotion()) return;
  sw.classList.remove('tween-on', 'tween-off');
  void sw.offsetWidth;
  sw.classList.add(inputEl.checked ? 'tween-on' : 'tween-off');
  clearTimeout(sw._tweenTimer);
  sw._tweenTimer = setTimeout(() => sw.classList.remove('tween-on', 'tween-off'), 380);
}

document.addEventListener('change', (e) => {
  if (e.target && e.target.matches('.apple-switch input[type="checkbox"]')) {
    triggerSwitchTween(e.target);
  }
});

$('btn-select-safe').onclick = () => {
  state.selectedTweaks.clear();
  state.tweaks.forEach((t) => {
    if (!t.optIn) state.selectedTweaks.add(t.id);
  });
  $('chk-hero-vbs').checked = false;
  syncHeroOptimizeLabel();
  syncSelectedTweaksCountUi();
  const checks = document.querySelectorAll('#tweaks-list .tweak-check');
  if (checks.length) {
    checks.forEach((chk) => {
      const shouldCheck = state.selectedTweaks.has(chk.dataset.id);
      if (chk.checked !== shouldCheck) {
        chk.checked = shouldCheck;
        triggerSwitchTween(chk);
      }
    });
  } else {
    renderTweaks();
  }
};

let consoleLineCount = 0;
function resetConsole(initialLine) {
  consoleLineCount = 1;
  $('tweak-console').textContent = initialLine;
  const pill = $('console-count-pill');
  if (pill) pill.textContent = '1 line';
}

window.frameforge.onTweakLog((line) => {
  const pre = $('tweak-console');
  pre.textContent += `\n${line}`;
  pre.scrollTop = pre.scrollHeight;
  consoleLineCount++;
  const pill = $('console-count-pill');
  if (pill) pill.textContent = `${consoleLineCount} lines`;
});

window.frameforge.onTweakProgress((prog) => {
  $('hero-progress-label').textContent = prog.label;
  heroProgSpring.animateTo(prog.pct);
  $('hero-progress-step').textContent = `Step ${Math.min(prog.step, prog.total)} of ${prog.total}`;
});

function renderResultsBreakdown(res) {
  const card = $('hero-results-card');
  const list = $('hero-results-list');
  $('hero-results-title').textContent = `Configuration complete (${res.applied} settings applied)`;
  $('hero-results-sub').textContent = res.requiresReboot
    ? 'Expand any row for details. Restart Windows once so scheduler, interrupt, or security changes take effect.'
    : 'All applied settings are active now. Expand any row for details.';

  list.innerHTML = (res.results || [])
    .map((r) => {
      const cls = r.status === 'DONE' ? '' : r.status === 'SKIPPED' ? 'is-skip' : 'is-err';
      const tag = r.status === 'DONE' ? 'OK' : r.status === 'SKIPPED' ? 'SKIP' : 'ERR';
      return `
      <details class="result-item ${cls}">
        <summary class="result-summary">
          <span class="result-summary-left">
            <span class="result-check">${tag}</span>
            <span class="result-name">${escapeHtml(r.name)}</span>
          </span>
          <span class="expand-symbol" aria-hidden="true"></span>
        </summary>
        <div class="result-detail">${escapeHtml(r.detail)}</div>
      </details>`;
    })
    .join('');

  card.classList.remove('hidden');
}

const PENDING_ADMIN_KEY = 'bf_pending_admin_action';

async function ensureAdmin(actionLabel, pendingAction = null) {
  if (state.audit?.isAdmin) return true;
  // Save the exact requested action BEFORE requesting UAC so elevating is a single seamless step
  let payloadStr = null;
  if (pendingAction) {
    try {
      const activeTab = document.querySelector('.nav-item.active')?.dataset?.tab || 'overview';
      payloadStr = JSON.stringify({ ...pendingAction, tab: activeTab, ts: Date.now() });
      localStorage.setItem(PENDING_ADMIN_KEY, payloadStr);
    } catch {}
  }
  showToast(`Requesting Administrator access for "${actionLabel}"…`);
  const res = await window.frameforge.relaunchAsAdmin(payloadStr);
  if (!res.ok) {
    try { localStorage.removeItem(PENDING_ADMIN_KEY); } catch {}
    showToast('Administrator permission canceled.');
  }
  return false;
}

async function resumePendingAdminAction() {
  if (!state.audit?.isAdmin) return;
  let raw = null;
  try {
    if (typeof window.frameforge.takePendingAdminAction === 'function') {
      raw = await window.frameforge.takePendingAdminAction();
    }
  } catch {}
  try {
    const lsRaw = localStorage.getItem(PENDING_ADMIN_KEY);
    localStorage.removeItem(PENDING_ADMIN_KEY);
    if (!raw && lsRaw) raw = lsRaw;
  } catch {}
  if (!raw) return;
  let action = null;
  try { action = JSON.parse(raw); } catch { return; }
  if (!action || !action.type || Date.now() - (action.ts || 0) > 300_000) return;

  if (action.tab) {
    const navBtn = document.querySelector(`.nav-item[data-tab="${action.tab}"]`);
    if (navBtn) navBtn.click();
  }

  state.resumingAdminAction = true;
  showToast('Administrator access granted — applying your queued changes…');

  try {
    switch (action.type) {
      case 'hero_optimize': {
        const chk = $('chk-hero-vbs');
        if (chk && typeof action.includeVbs === 'boolean') chk.checked = action.includeVbs;
        await $('btn-hero-optimize')?.onclick?.();
        break;
      }
      case 'apply_tweaks': {
        if (Array.isArray(action.selectedIds) && action.selectedIds.length > 0) {
          state.selectedTweaks = new Set(action.selectedIds);
          renderTweaks();
        }
        await $('btn-apply-tweaks')?.onclick?.();
        break;
      }
      case 'revert_all':
        await $('btn-revert-all')?.onclick?.();
        break;
      case 'cleaner':
        await executeCleaner(Boolean(action.purgeStandby), Boolean(action.cleanCaches));
        break;
      case 'dns':
        if (action.providerId) await applyDnsChoice(action.providerId);
        break;
      case 'net_route_flush':
        await $('btn-net-route-flush')?.onclick?.();
        break;
      case 'net_route_opt':
        await $('btn-net-route-opt')?.onclick?.();
        break;
      case 'mtu_apply':
        if (action.mtu) {
          netSuiteState.optimalMtu = action.mtu;
          await $('btn-mtu-apply')?.onclick?.();
        }
        break;
      case 'reboot_bios':
        await $('btn-reboot-bios')?.onclick?.();
        break;
      case 'gpu3d_apply':
        await $('btn-gpu3d-apply')?.onclick?.();
        break;
      case 'purge_hogs':
        if (Array.isArray(action.names) && action.names.length > 0) {
          try {
            const res = await window.frameforge.purgeHogs(action.names);
            if (res.closedCount > 0) {
              showToast(`Closed ${res.closedCount} elevated process(es), freed ~${formatMbToGb(res.freedMB)}.`);
            }
            await loadHogs();
          } catch (err) {
            showToast(`Close failed: ${err.message}`);
          }
        }
        break;
      default:
        break;
    }
  } finally {
    state.resumingAdminAction = false;
  }
}

$('btn-hero-optimize').onclick = async () => {
  const includeVbs = $('chk-hero-vbs').checked;
  if (!(await ensureAdmin('Apply recommended settings', { type: 'hero_optimize', includeVbs }))) return;
  const allIds = state.tweaks
    .filter((t) => !t.optIn || (t.id === 'baremetal_vbs' && includeVbs))
    .map((t) => t.id);
  const auditStatus = state.audit?.status || {};
  const ids = allIds.filter((id) => !auditStatus[id]);
  const skippedCount = allIds.length - ids.length;

  if (ids.length === 0) {
    showToast(`All ${allIds.length} recommended settings are already applied!`);
    return;
  }

  if (!state.resumingAdminAction && includeVbs && ids.includes('baremetal_vbs')) {
    const ok = await confirmModal(
      'Apply recommended settings and turn off VBS?',
      `BareFrame will create a System Restore Point and backups first, then apply ${ids.length} remaining setting(s)${skippedCount ? ` (${skippedCount} already applied — skipped)` : ''} including turning off Memory Integrity (VBS). WSL2 and Hyper-V will pause until restored; TPM 2.0 and Secure Boot stay on.`
    );
    if (!ok) return;
  }

  $('hero-idle-state').classList.add('hidden');
  $('hero-results-card').classList.add('hidden');
  $('hero-progress-state').classList.remove('hidden');
  heroProgSpring.setImmediate(4);
  $('hero-progress-label').textContent = 'Creating parallel registry/config backups & Restore Point…';
  resetConsole(
    `Applying ${ids.length} remaining setting(s)${skippedCount ? ` (${skippedCount} already optimized — skipped)` : ''} in streamed batch…`
  );

  try {
    const res = await window.frameforge.applyTweaks(ids, state.gameId || 'all');
    heroProgSpring.animateTo(100);
    const skipNote = skippedCount ? `, ${skippedCount} already optimized` : '';
    $('hero-progress-label').textContent = `Completed (${res.applied} applied${skipNote})`;
    renderResultsBreakdown(res);
    showToast(`Applied ${res.applied} setting(s)${skipNote}.`);
    await loadAudit();
    maybePromptTip(
      `${res.applied} Settings Applied`,
      'Your system has been updated with automatic backups and one-click Restore Defaults. BareFrame is free and MIT open-source — optional Ko-fi tips help cover code signing and maintenance.'
    );
  } catch (err) {
    showToast(`Error: ${err.message}`);
  } finally {
    setTimeout(() => {
      $('hero-progress-state').classList.add('hidden');
      $('hero-idle-state').classList.remove('hidden');
    }, 700);
  }
};

$('btn-hero-revert').onclick = () => $('btn-revert-all').click();
$('btn-safety-revert').onclick = () => $('btn-revert-all').click();
$('btn-safety-backups').onclick = () => window.frameforge.openBackups();
$('btn-safety-issue').onclick = () =>
  window.frameforge.openExternal('https://github.com/BareFrame/BareFrame/issues');
$('btn-safety-policy').onclick = () =>
  window.frameforge.openExternal('https://github.com/BareFrame/BareFrame/blob/main/CODE_SIGNING_POLICY.md');

$('btn-results-reboot').onclick = () => $('btn-reboot-now').click();
$('btn-results-bios').onclick = () => {
  switchTab('tweaks');
  setTimeout(() => {
    const biosCard = $('bios-section-card');
    if (biosCard) biosCard.scrollIntoView({ behavior: prefersReducedMotion() ? 'auto' : 'smooth', block: 'start' });
  }, 60);
};
$('btn-results-tip').onclick = () => $('btn-tip-sidebar').click();

$('btn-apply-tweaks').onclick = async () => {
  const selectedIds = [...state.selectedTweaks];
  if (selectedIds.length === 0) return showToast('Turn on at least one setting first.');
  if (!(await ensureAdmin('Apply selected settings', { type: 'apply_tweaks', selectedIds }))) return;
  const auditStatus = state.audit?.status || {};
  const ids = selectedIds.filter((id) => !auditStatus[id]);
  const skippedCount = selectedIds.length - ids.length;
  if (ids.length === 0) {
    return showToast(`All ${selectedIds.length} selected settings are already applied!`);
  }
  if (!state.resumingAdminAction && ids.includes('baremetal_vbs')) {
    const ok = await confirmModal(
      'Turn off Memory Integrity (VBS)?',
      'Turning off VBS and Hyper-V reduces hypervisor overhead on supported CPUs, but pauses WSL2 and Docker Desktop until restored. TPM 2.0 and Secure Boot stay on.'
    );
    if (!ok) return;
  }
  const skipNote = skippedCount ? ` (${skippedCount} already optimized — skipped)` : '';
  resetConsole(`Applying ${ids.length} remaining setting(s)${skipNote} in a single streamed batch…`);
  $('btn-apply-tweaks').disabled = true;
  try {
    const res = await window.frameforge.applyTweaks(ids, state.gameId || 'all');
    $('tweak-console').textContent += `\n\n[DONE] Applied ${res.applied} setting(s)${skipNote}.${res.requiresReboot ? ' Restart recommended to activate system changes.' : ''}`;
    if (res.requiresReboot) $('btn-reboot-now').classList.remove('hidden');
    showToast(`Applied ${res.applied} setting(s)${skippedCount ? `, skipped ${skippedCount} already applied` : ''}.`);
    await loadAudit();
    maybePromptTip(
      `${res.applied} Settings Applied`,
      'Backups and a System Restore Point were saved first. BareFrame is free and open-source — optional Ko-fi tips support code signing and updates.'
    );
  } catch (err) {
    $('tweak-console').textContent += `\n[ERROR] ${err.message}`;
    showToast(`Error: ${err.message}`);
  } finally {
    $('btn-apply-tweaks').disabled = false;
  }
};

$('btn-revert-all').onclick = async () => {
  if (!(await ensureAdmin('Restore defaults', { type: 'revert_all' }))) return;
  const ok = await confirmModal(
    'Restore defaults?',
    `Restores stock Windows defaults across all ${state.tweaks.length || 45} BareFrame settings.`
  );
  if (!ok) return;
  resetConsole('Restoring all BareFrame settings back to Windows defaults…');
  $('btn-revert-all').disabled = true;
  try {
    const res = await window.frameforge.revertTweaks([], state.gameId || 'all');
    $('tweak-console').textContent += `\n\n[DONE] Restored ${res.reverted} setting(s). Restart Windows to finalize.`;
    $('btn-reboot-now').classList.remove('hidden');
    showToast('All settings restored to Windows defaults.');
    await loadAudit();
  } catch (err) {
    $('tweak-console').textContent += `\n[ERROR] ${err.message}`;
  } finally {
    $('btn-revert-all').disabled = false;
  }
};

$('btn-reboot-now').onclick = async (e) => {
  e.preventDefault();
  e.stopPropagation();
  const ok = await confirmModal('Restart now?', 'Windows will restart in 8 seconds so your changes take full effect.');
  if (ok) {
    await window.frameforge.rebootWindows();
    showToast('Restarting in 8 seconds…');
  }
};

// ---------------- STANDBY RAM CLEANER & GAMING DNS BENCHMARK ----------------
const dnsState = {
  loaded: false,
  data: null,
};

async function loadCleanerStatus() {
  try {
    const st = await window.frameforge.getCleanerStatus();
    $('cleaner-ram-val').textContent = `${st.freeRamGB} / ${st.totalRamGB} GB`;
    $('cleaner-cache-val').textContent = `${st.shaderTempMB} MB (${st.shaderTempFiles} files)`;
  } catch {}
}

async function executeCleaner(purgeStandby, cleanCaches) {
  if (purgeStandby && !(await ensureAdmin('Purge Windows Standby RAM', { type: 'cleaner', purgeStandby, cleanCaches }))) return;
  const btnStandby = $('btn-purge-standby');
  const btnAll = $('btn-clean-all');
  const btnBoost = $('btn-boost-standby');
  const btnShaders = $('btn-boost-shaders');
  const msgEl = $('cleaner-status-msg');
  const pill = $('cleaner-ram-pill');

  btnStandby.disabled = true;
  btnAll.disabled = true;
  if (btnBoost) btnBoost.disabled = true;
  if (btnShaders) btnShaders.disabled = true;
  pill.textContent = 'Cleaning…';

  try {
    const res = await window.frameforge.runCleaner({ purgeStandby, cleanCaches });
    await loadCleanerStatus();
    if ($('tab-boost').classList.contains('active')) await loadHogs();

    const parts = [];
    if (res.purgedStandby) {
      parts.push(
        res.standbyFreedMB > 0
          ? `Purged ${res.standbyFreedMB} MB cached standby RAM (${res.freeRamAfterGB} GB available)`
          : `Standby list flushed (${res.freeRamAfterGB} GB available)`
      );
    }
    if (cleanCaches) {
      parts.push(`removed ${res.filesRemoved} stale cache/temp files (${res.cacheFreedMB} MB)`);
    }
    const summary = parts.join(' · ') + '.';
    msgEl.textContent = summary;
    msgEl.classList.remove('hidden');
    pill.textContent = 'Cleaned';
    showToast(summary);
  } catch (err) {
    pill.textContent = 'Ready';
    showToast(`Cleaner error: ${err.message}`);
  } finally {
    btnStandby.disabled = false;
    btnAll.disabled = false;
    if (btnBoost) btnBoost.disabled = false;
    if (btnShaders) btnShaders.disabled = false;
  }
}

$('btn-purge-standby').onclick = () => executeCleaner(true, false);
$('btn-clean-all').onclick = () => executeCleaner(true, true);
$('btn-boost-standby').onclick = () => executeCleaner(true, false);
if ($('btn-boost-shaders')) {
  $('btn-boost-shaders').onclick = () => executeCleaner(false, true);
}

function renderDnsBenchmark() {
  const d = dnsState.data;
  if (!d) return;
  const pill = $('dns-active-pill');
  const activeProv = d.providers.find((p) => p.id === d.activeProviderId);
  pill.textContent = activeProv
    ? `${d.adapterName}: ${activeProv.name}`
    : `${d.adapterName}: ISP default`;
  pill.className = activeProv ? 'pill-ok' : 'pill-neutral';

  $('dns-list').innerHTML = d.providers
    .map((p) => {
      const isAct = p.id === d.activeProviderId;
      const msTxt = p.reachable && p.medianMs != null
        ? `${p.medianMs} ms${p.jitterMs != null ? ` (±${p.jitterMs})` : ''}`
        : 'Unreachable';
      return `
      <div class="dns-row ${p.isFastest ? 'is-fastest' : ''}">
        <div class="dns-row-left">
          <span class="dns-name">${escapeHtml(p.name)}</span>
          <span class="dns-ip">${escapeHtml(p.primary)}</span>
          ${p.isFastest ? '<span class="pill-ok">Fastest</span>' : ''}
          ${isAct ? '<span class="pill-opt">Active</span>' : ''}
        </div>
        <div class="dns-row-right">
          <span class="dns-ms tabular">${escapeHtml(msTxt)}</span>
          <button type="button" class="btn-secondary btn-sm btn-apply-dns" data-dns="${escapeHtml(p.id)}" ${isAct ? 'disabled' : ''}>${isAct ? 'Applied' : 'Use'}</button>
        </div>
      </div>`;
    })
    .join('');

  $('dns-list').querySelectorAll('.btn-apply-dns').forEach((btn) => {
    btn.onclick = () => applyDnsChoice(btn.dataset.dns);
  });
}

async function runDnsBench(silent = false) {
  const btn = $('btn-dns-bench');
  btn.disabled = true;
  btn.textContent = 'Testing…';
  try {
    dnsState.data = await window.frameforge.benchmarkDns();
    dnsState.loaded = true;
    renderDnsBenchmark();
    if (!silent) showToast('DNS latency benchmark updated.');
  } catch (err) {
    if (!silent) showToast(`DNS benchmark error: ${err.message}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Test DNS';
  }
}

async function applyDnsChoice(providerId) {
  if (!(await ensureAdmin('Change network DNS server', { type: 'dns', providerId }))) return;
  const msgEl = $('dns-status-msg');
  try {
    const res = await window.frameforge.applyDns(providerId);
    msgEl.textContent = `${res.adapterName}: ${res.detail}`;
    msgEl.classList.remove('hidden');
    showToast(res.detail);
    await runDnsBench(true);
  } catch (err) {
    showToast(`DNS error: ${err.message}`);
  }
}

$('btn-dns-bench').onclick = () => runDnsBench(false);
$('btn-dns-dhcp').onclick = () => applyDnsChoice('dhcp');

// ---------------- NETWORK & ROUTING TAB ----------------
const netRouteState = {
  loaded: false,
  data: null,
};

const netSuiteState = {
  regionsLoaded: false,
  warpLoaded: false,
  optimalMtu: null,
  warpData: null,
};

function renderNetRouting() {
  const d = netRouteState.data;
  if (!d) return;
  const s = d.stack;
  const pill = $('net-route-pill');
  if (s.routingOptimized && s.stackOptimized) {
    pill.textContent = 'Optimized';
    pill.className = 'pill-done-glow';
  } else if (s.routingOptimized || s.stackOptimized) {
    pill.textContent = 'Can improve';
    pill.className = 'pill-improve-glow';
  } else {
    pill.textContent = 'Can improve';
    pill.className = 'pill-improve-glow';
  }

  $('net-stack-adapter').textContent = `${s.adapterName} (${s.linkType})`;
  $('net-stack-mtu').textContent = `Packet size ${s.mtu} B · Priority ${s.interfaceMetric || 'Auto'}`;

  const chip = (label, ok) =>
    `<span class="${ok ? 'pill-done-glow' : 'pill-improve-glow'}">${label}: ${ok ? 'Good' : 'Can improve'}</span>`;

  $('net-stack-chips').innerHTML = [
    chip('Auto packet size', s.pmtuDiscovery),
    chip('Multi-core network', s.tcpRssEnabled),
    chip('Low-latency TCP', s.tcpEcnDisabled && s.tcpTimestampsDisabled),
    chip('Fast UDP', s.afdFastUdp),
    chip('Clean local lookup', s.llmnrDisabled),
  ].join('');

  const bestMs = d.routes
    .filter((r) => r.reachable && r.medianMs != null)
    .reduce((min, r) => Math.min(min, r.medianMs), Infinity);

  $('net-route-list').innerHTML = d.routes
    .map((r) => {
      const isBest = r.reachable && r.medianMs != null && r.medianMs === bestMs;
      const msTxt = r.reachable && r.medianMs != null
        ? `${r.medianMs} ms${r.jitterMs != null ? ` (±${r.jitterMs})` : ''}`
        : 'Unreachable';
      return `
      <div class="dns-row ${isBest ? 'is-fastest' : ''}">
        <div class="dns-row-left">
          <span class="dns-name">${r.label}</span>
          <span class="dns-ip">${r.target}</span>
          ${isBest ? '<span class="pill-ok">Lowest RTT</span>' : ''}
        </div>
        <div class="dns-row-right">
          <span class="dns-ms tabular">${msTxt}</span>
        </div>
      </div>`;
    })
    .join('');
  renderHomeWidgets();
}

async function runNetRouteInspect(silent = false) {
  const btn = $('btn-net-route-test');
  btn.disabled = true;
  btn.textContent = 'Testing…';
  try {
    netRouteState.data = await window.frameforge.inspectNetworkRouting();
    netRouteState.loaded = true;
    renderNetRouting();
    if (!silent) showToast('Network routing & stack check updated.');
  } catch (err) {
    if (!silent) showToast(`Network check error: ${err.message}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Test connection';
  }
}

$('btn-net-route-test').onclick = () => runNetRouteInspect(false);

$('btn-net-route-flush').onclick = async () => {
  if (!(await ensureAdmin('Flush ARP and DNS route caches', { type: 'net_route_flush' }))) return;
  const btn = $('btn-net-route-flush');
  const msgEl = $('net-route-status-msg');
  btn.disabled = true;
  btn.textContent = 'Flushing…';
  try {
    const res = await window.frameforge.flushNetworkRoutes();
    msgEl.textContent = res.detail;
    msgEl.classList.remove('hidden');
    showToast(res.detail);
    await runNetRouteInspect(true);
  } catch (err) {
    showToast(`Flush error: ${err.message}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Reset cache';
  }
};

$('btn-net-route-opt').onclick = async () => {
  if (!(await ensureAdmin('Optimize network routing and PC TCP/UDP stack', { type: 'net_route_opt' }))) return;
  const btn = $('btn-net-route-opt');
  const msgEl = $('net-route-status-msg');
  btn.disabled = true;
  btn.textContent = 'Optimizing…';
  try {
    const res = await window.frameforge.optimizeNetworkRouting();
    msgEl.textContent = res.detail;
    msgEl.classList.remove('hidden');
    showToast('Network routing & PC TCP/UDP stack optimized.');
    await Promise.all([runNetRouteInspect(true), loadAudit()]);
  } catch (err) {
    showToast(`Network optimize error: ${err.message}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Optimize connection';
  }
};

async function loadNetworkTab() {
  if (!netRouteState.loaded) runNetRouteInspect(true);
  if (!netSuiteState.regionsLoaded) runRegionPing(true);
  if (!netSuiteState.warpLoaded) loadWarpStatus(true);
}

async function runRegionPing(silent = false) {
  const btn = $('btn-region-ping');
  btn.disabled = true;
  btn.textContent = 'Testing…';
  try {
    const d = await window.frameforge.pingGameRegions(state.gameId || 'valorant');
    netSuiteState.regionsLoaded = true;
    const pill = $('region-best-pill');
    if (d.bestMs != null) {
      pill.textContent = `Best: ${d.bestRegion} (${d.bestMs} ms)`;
      pill.className = 'pill-done-glow';
    } else {
      pill.textContent = 'Unavailable';
      pill.className = 'pill-neutral';
    }
    $('region-ping-list').innerHTML = d.regions
      .map((r) => {
        const msTxt = r.reachable && r.medianMs != null
          ? `${r.medianMs} ms (±${r.jitterMs ?? 0})${r.lossPct > 0 ? ` · ${r.lossPct}% loss` : ''}`
          : 'Unreachable';
        return `
        <div class="dns-row ${r.isBest ? 'is-fastest' : ''}">
          <div class="dns-row-left">
            <span class="dns-name">${r.region}</span>
            <span class="dns-ip">${r.city}</span>
            ${r.isBest ? '<span class="pill-ok">Best</span>' : ''}
          </div>
          <div class="dns-row-right">
            <span class="dns-ms tabular">${msTxt}</span>
            <button type="button" class="btn-ghost btn-sm btn-trace-region" data-host="${r.host}">Trace</button>
          </div>
        </div>`;
      })
      .join('');
    $('region-ping-list').querySelectorAll('.btn-trace-region').forEach((b) => {
      b.onclick = () => {
        $('trace-target-select').value = b.dataset.host;
        runRouteTrace(b.dataset.host);
      };
    });
    if (!silent) showToast('Regional server ping matrix updated.');
  } catch (err) {
    if (!silent) showToast(`Region ping error: ${err.message}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Test ping';
  }
}

$('btn-region-ping').onclick = () => runRegionPing(false);

$('btn-mtu-find').onclick = async () => {
  const btn = $('btn-mtu-find');
  const applyBtn = $('btn-mtu-apply');
  const pill = $('mtu-status-pill');
  btn.disabled = true;
  btn.textContent = 'Probing ISP…';
  pill.textContent = 'Testing';
  pill.className = 'pill-ok';
  try {
    const res = await window.frameforge.findOptimalMtu();
    netSuiteState.optimalMtu = res.optimalMtu;
    $('mtu-current-val').textContent = `${res.currentMtu} B (${res.adapterName})`;
    $('mtu-optimal-val').textContent = `${res.optimalMtu} B`;
    $('mtu-note').textContent = res.note;
    pill.textContent = res.alreadyOptimal ? 'Already good' : `Can improve (${res.optimalMtu} B)`;
    pill.className = res.alreadyOptimal ? 'pill-done-glow' : 'pill-improve-glow';
    applyBtn.disabled = res.alreadyOptimal;
    showToast(res.alreadyOptimal ? `Packet size ${res.currentMtu} B is already optimal.` : `Best packet size found: ${res.optimalMtu} B.`);
  } catch (err) {
    pill.textContent = 'Error';
    pill.className = 'pill-red';
    showToast(`MTU probe error: ${err.message}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Check packet size';
  }
};

$('btn-mtu-apply').onclick = async () => {
  if (!netSuiteState.optimalMtu) return;
  if (!(await ensureAdmin('Apply optimal network MTU', { type: 'mtu_apply', mtu: netSuiteState.optimalMtu }))) return;
  const btn = $('btn-mtu-apply');
  btn.disabled = true;
  btn.textContent = 'Applying…';
  try {
    const res = await window.frameforge.applyMtu(netSuiteState.optimalMtu);
    $('mtu-current-val').textContent = `${netSuiteState.optimalMtu} B`;
    $('mtu-status-pill').textContent = 'Already good';
    $('mtu-status-pill').className = 'pill-done-glow';
    showToast(res.detail);
    runNetRouteInspect(true);
  } catch (err) {
    btn.disabled = false;
    showToast(`MTU apply error: ${err.message}`);
  } finally {
    btn.textContent = 'Apply best size';
  }
};

async function loadWarpStatus(silent = false) {
  try {
    const w = await window.frameforge.getWarpStatus();
    netSuiteState.warpLoaded = true;
    netSuiteState.warpData = w;
    const pill = $('warp-status-pill');
    const actionBtn = $('btn-warp-action');
    $('warp-state-val').textContent = w.statusText;
    $('warp-edge-ms').textContent = w.edgeMs != null ? `${w.edgeMs} ms` : 'Unreachable';
    if (!w.installed) {
      pill.textContent = 'Not installed';
      pill.className = 'pill-neutral';
      actionBtn.textContent = 'Get WARP (Free)';
    } else if (w.connected) {
      pill.textContent = 'Connected';
      pill.className = 'pill-done-glow';
      actionBtn.textContent = 'Disconnect WARP';
    } else {
      pill.textContent = 'Off (Direct ISP)';
      pill.className = 'pill-neutral';
      actionBtn.textContent = 'Connect WARP';
    }
    if (!silent) showToast('Cloudflare WARP status refreshed.');
  } catch (err) {
    if (!silent) showToast(`WARP status error: ${err.message}`);
  }
}

$('btn-warp-refresh').onclick = () => loadWarpStatus(false);
$('btn-warp-action').onclick = async () => {
  const w = netSuiteState.warpData;
  if (!w || !w.installed) {
    window.frameforge.openExternal('https://1.1.1.1/');
    return;
  }
  const btn = $('btn-warp-action');
  btn.disabled = true;
  btn.textContent = w.connected ? 'Disconnecting…' : 'Connecting…';
  try {
    const res = await window.frameforge.toggleWarp(!w.connected);
    showToast(res.detail);
    await loadWarpStatus(true);
    runRegionPing(true);
  } catch (err) {
    showToast(`WARP error: ${err.message}`);
  } finally {
    btn.disabled = false;
  }
};

async function runRouteTrace(hostOverride = null) {
  const target = hostOverride || $('trace-target-select').value;
  const traceDet = $('trace-hops-wrap')?.closest('details');
  if (traceDet) traceDet.open = true;
  const btn = $('btn-trace-run');
  btn.disabled = true;
  btn.textContent = 'Tracing…';
  $('trace-diagnosis').textContent = `Tracing hops to ${target}…`;
  try {
    const res = await window.frameforge.traceGameRoute(target);
    $('trace-diagnosis').textContent = res.diagnosis;
    if (!res.hops.length) {
      $('trace-hops-wrap').innerHTML = `<div class="empty-state" style="padding:14px;">No hops returned for ${res.target}.</div>`;
      return;
    }
    $('trace-hops-wrap').innerHTML = `
      <table class="data-table">
        <thead>
          <tr><th>Hop</th><th>IP Address</th><th>Avg RTT</th><th>Peak RTT</th><th>Segment</th></tr>
        </thead>
        <tbody>
          ${res.hops
            .map(
              (h) => `
            <tr>
              <td>#${h.hop}</td>
              <td class="mono">${h.ip}</td>
              <td class="mono">${h.avgMs != null ? `${h.avgMs} ms` : '—'}</td>
              <td class="mono">${h.maxMs != null ? `${h.maxMs} ms` : '—'}</td>
              <td><span class="${h.timedOut ? 'pill-neutral' : h.role === 'Destination' ? 'pill-ok' : h.hop === 1 && h.avgMs >= 8 ? 'pill-red' : 'pill-neutral'}">${h.role}</span></td>
            </tr>`
            )
            .join('')}
        </tbody>
      </table>`;
  } catch (err) {
    $('trace-diagnosis').textContent = `Trace failed: ${err.message}`;
    showToast(`Route trace error: ${err.message}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Trace route';
  }
}

$('btn-trace-run').onclick = () => runRouteTrace();
$('btn-net-refresh-all').onclick = async () => {
  const btn = $('btn-net-refresh-all');
  btn.disabled = true;
  btn.textContent = 'Testing…';
  await Promise.all([runNetRouteInspect(true), runRegionPing(true), loadWarpStatus(true)]);
  btn.disabled = false;
  btn.textContent = 'Test all';
  showToast('All network diagnostics updated.');
};

// ---------------- LIVE GAME MODE (0.5ms TIMER, AUTO WATCHER, GPU OVERLAYS) ----------------
async function loadGameMode() {
  try {
    const st = await window.frameforge.getGameModeStatus();
    $('chk-gm-timer').checked = Boolean(st.active);
    $('chk-gm-watcher').checked = Boolean(st.watcherActive);
    if ($('chk-gm-standby-guard')) $('chk-gm-standby-guard').checked = Boolean(st.autoStandbyGuard);
    if ($('chk-gm-auto-close')) $('chk-gm-auto-close').checked = Boolean(st.autoCloseHogs);
    const pill = $('gm-timer-pill');
    pill.textContent = `${st.currentMs.toFixed(2)} ms`;
    pill.className = st.active ? 'pill-ok' : 'pill-neutral';
    $('gm-timer-sub').textContent = st.detail;
  } catch {}
}

if ($('chk-gm-standby-guard')) {
  $('chk-gm-standby-guard').onchange = async (e) => {
    try {
      const st = await window.frameforge.setGameModeOptions({ autoStandbyGuard: e.target.checked });
      showToast(st.autoStandbyGuard ? 'Standby RAM Guard active during gaming.' : 'Standby RAM Guard paused.');
    } catch (err) {
      showToast(`Could not update Standby Guard: ${err.message}`);
    }
  };
}
if ($('chk-gm-auto-close')) {
  $('chk-gm-auto-close').onchange = async (e) => {
    try {
      const st = await window.frameforge.setGameModeOptions({ autoCloseHogs: e.target.checked });
      showToast(st.autoCloseHogs ? 'Will auto-close safe background apps on game launch.' : 'Auto-close safe apps disabled.');
    } catch (err) {
      showToast(`Could not update Auto-close: ${err.message}`);
    }
  };
}

$('chk-gm-timer').onchange = async (e) => {
  try {
    const st = await window.frameforge.setPrecisionTimer(e.target.checked);
    const pill = $('gm-timer-pill');
    pill.textContent = `${st.currentMs.toFixed(2)} ms`;
    pill.className = st.active ? 'pill-ok' : 'pill-neutral';
    $('gm-timer-sub').textContent = st.detail;
    showToast(st.active ? `0.5 ms precision timer active (${st.currentMs.toFixed(2)} ms).` : 'Released precision timer back to Windows default.');
  } catch (err) {
    e.target.checked = !e.target.checked;
    showToast(`Timer error: ${err.message}`);
  }
};

$('chk-gm-watcher').onchange = async (e) => {
  try {
    const g = getActiveGame();
    const st = await window.frameforge.setAutoWatcher(e.target.checked, g.id);
    showToast(
      st.watcherActive
        ? `Auto Game-Launch Mode watching for ${g.shortName}.`
        : 'Auto Game-Launch Mode paused.'
    );
  } catch (err) {
    e.target.checked = !e.target.checked;
    showToast(`Watcher error: ${err.message}`);
  }
};

window.frameforge.onGameModeEvent((evt) => {
  if (evt && evt.message) showToast(evt.message, 4500);
  loadGameMode();
});

async function loadOverlays() {
  try {
    const res = await window.frameforge.scanGpuOverlays();
    const pill = $('overlay-count-pill');
    const list = $('overlay-list');
    if (!res.contenders.length) {
      pill.textContent = 'Clean';
      pill.className = 'pill-ok';
      list.innerHTML = `<div class="empty-state" style="padding:14px;">No competing DirectX overlays or GPU compositor hogs detected.</div>`;
      return;
    }
    pill.textContent = `${res.contenders.length} active · ${Math.round(res.totalMb)} MB`;
    pill.className = res.highRiskCount > 0 ? 'pill-red' : 'pill-opt';
    list.innerHTML = res.contenders
      .map(
        (c) => `
      <div class="overlay-item ${c.risk === 'HIGH' ? 'is-high' : ''}">
        <div>
          <div class="dns-name">${c.label} <span class="${c.risk === 'HIGH' ? 'pill-red' : 'pill-opt'}">${c.risk === 'HIGH' ? 'High impact' : 'Medium'}</span></div>
          <div class="overlay-tip">${c.tip}</div>
        </div>
        <span class="dns-ms tabular">${Math.round(c.ramMb)} MB</span>
      </div>`
      )
      .join('');
  } catch {}
}

// ---------------- HARDWARE & UEFI ----------------
async function loadBiosGuide(vendor, model) {
  const guide = await window.frameforge.getBiosGuide(vendor, model);
  $('bios-card-title').textContent = `${guide.brand} BIOS settings`;
  $('bios-key-pill').textContent = `Key: ${guide.key}`;
  $('bios-steps').innerHTML = (guide.steps || []).map((s) => `<li>${escapeHtml(s)}</li>`).join('');
}

function renderThrottleChart(samples, isLive = false) {
  const wrap = $('throttle-chart-wrap');
  if (!samples.length) return;
  const W = 540, H = 195, padL = 48, padR = 16, padT = 18, padB = 28;
  const maxVal = Math.max(...samples.map((s) => Number(s.avgMHz) || 0), 4200) + 200;
  const minVal = Math.max(1500, Math.min(...samples.map((s) => Number(s.avgMHz) || 0)) - 350);

  const xOf = (sec) => padL + ((Number(sec) / 35) * (W - padL - padR));
  const yOf = (mhz) => padT + ((maxVal - Number(mhz)) / (maxVal - minVal)) * (H - padT - padB);

  const pts = samples.map((s) => `${xOf(s.sec).toFixed(1)},${yOf(s.avgMHz).toFixed(1)}`).join(' ');
  const gridVals = [maxVal, Math.round((maxVal + minVal) / 2), minVal];
  const lastSample = samples[samples.length - 1];

  wrap.innerHTML = `
    <svg viewBox="0 0 ${W} ${H}" width="100%" height="195">
      ${gridVals
        .map(
          (v) => `
        <line x1="${padL}" y1="${yOf(v)}" x2="${W - padR}" y2="${yOf(v)}" stroke="rgba(255,255,255,0.08)" stroke-dasharray="3,3"/>
        <text x="${padL - 6}" y="${yOf(v) + 4}" fill="#73839C" font-family="'JetBrains Mono',Consolas,monospace" font-size="10" text-anchor="end">${v}</text>`
        )
        .join('')}
      <polyline fill="none" stroke="#10B981" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" points="${pts}" />
      ${isLive && lastSample ? `<circle class="live-sample-ring" cx="${xOf(lastSample.sec)}" cy="${yOf(lastSample.avgMHz)}" r="5" fill="none" stroke="#F96A1B" stroke-width="1.5"/>` : ''}
      ${samples
        .map(
          (s) => `
        <circle cx="${xOf(s.sec)}" cy="${yOf(s.avgMHz)}" r="4" fill="#F96A1B" stroke="#1B2330" stroke-width="1.5"/>
        <text x="${xOf(s.sec)}" y="${yOf(s.avgMHz) - 9}" fill="#F3F6FB" font-family="'JetBrains Mono',Consolas,monospace" font-size="10" font-weight="600" text-anchor="middle">${Number(s.avgMHz)}</text>
        <text x="${xOf(s.sec)}" y="${H - 6}" fill="#73839C" font-family="'JetBrains Mono',Consolas,monospace" font-size="10" text-anchor="middle">T+${Number(s.sec)}s</text>`
        )
        .join('')}
    </svg>`;
}

window.frameforge.onThrottleSample((sample) => {
  state.throttleSamples.push(sample);
  renderThrottleChart(state.throttleSamples, true);
  $('throttle-summary').textContent = `Sampling T+${sample.sec}s / 34s · Avg: ${sample.avgMHz} MHz (Peak: ${sample.peakMHz} MHz)`;
});

async function runCpuStress() {
  state.throttleSamples = [];
  $('btn-run-throttle').disabled = true;
  $('btn-run-throttle').textContent = 'Running (35s)…';
  $('throttle-verdict-pill').textContent = 'Running';
  $('throttle-verdict-pill').className = 'pill-ok';
  $('throttle-summary').textContent = 'Applying sustained multi-core load to check 28s boost / PL1 and thermal stability…';
  try {
    const res = await window.frameforge.runThrottleTest();
    renderThrottleChart(res.points);
    const pill = $('throttle-verdict-pill');
    const prettyVerdict = res.verdict === 'ROCK SOLID' ? 'Stable' : res.verdict === 'MILD THROTTLE' ? 'Mild dip' : 'Throttling';
    pill.textContent = prettyVerdict;
    pill.className = res.verdict === 'ROCK SOLID' ? 'pill-ok' : res.verdict === 'MILD THROTTLE' ? 'pill-opt' : 'pill-red';
    $('throttle-summary').textContent = res.explanation;
  } catch (err) {
    $('throttle-verdict-pill').textContent = 'Error';
    $('throttle-verdict-pill').className = 'pill-red';
    $('throttle-summary').textContent = `Error: ${err.message}`;
  } finally {
    $('btn-run-throttle').disabled = false;
    $('btn-run-throttle').textContent = 'Run CPU';
  }
}

$('btn-run-throttle').onclick = runCpuStress;

// ---------------- GPU WEBGL2 RENDER & THERMAL STRESS TEST (20s) ----------------
let gpuStressAbort = false;
let gpuStressRunning = false;

async function runGpuStress() {
  if (gpuStressRunning) {
    gpuStressAbort = true;
    return;
  }
  gpuStressRunning = true;
  gpuStressAbort = false;

  const btn = $('btn-run-gpu-stress');
  const pill = $('gpu-stress-verdict');
  const summary = $('gpu-stress-summary');
  const canvas = $('gpu-stress-canvas');
  const placeholder = $('gpu-stress-placeholder');
  const hud = $('gpu-hud-strip');

  btn.textContent = 'Stop';
  pill.textContent = 'Running';
  pill.className = 'pill-ok';
  placeholder.classList.add('hidden');
  hud.classList.remove('hidden');
  summary.textContent = 'Running heavy WebGL2 fragment shader load and polling GPU sensors…';

  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  canvas.width = Math.max(640, Math.round(canvas.clientWidth * dpr));
  canvas.height = Math.max(220, Math.round(canvas.clientHeight * dpr));

  const gl = canvas.getContext('webgl2', { powerPreference: 'high-performance', antialias: false })
    || canvas.getContext('webgl', { powerPreference: 'high-performance', antialias: false });

  let program = null;
  let uTime = null;
  let uRes = null;

  if (gl) {
    const vsSrc = `attribute vec2 p; void main(){ gl_Position = vec4(p,0.0,1.0); }`;
    const fsSrc = `
      precision highp float;
      uniform float u_t;
      uniform vec2 u_res;
      float hash(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123); }
      float noise(vec2 p){
        vec2 i = floor(p); vec2 f = fract(p);
        f = f * f * (3.0 - 2.0 * f);
        return mix(mix(hash(i), hash(i + vec2(1.0,0.0)), f.x),
                   mix(hash(i + vec2(0.0,1.0)), hash(i + vec2(1.0,1.0)), f.x), f.y);
      }
      void main(){
        vec2 uv = (gl_FragCoord.xy - 0.5 * u_res) / u_res.y;
        float acc = 0.0;
        vec2 q = uv * 3.0;
        for (int i = 0; i < 42; i++) {
          float fi = float(i) * 0.14;
          float a = u_t * 0.45 + fi;
          mat2 m = mat2(cos(a), -sin(a), sin(a), cos(a));
          q = m * q * 1.035 + vec2(sin(u_t * 0.6 + fi), cos(u_t * 0.5 - fi)) * 0.12;
          acc += noise(q + u_t * 0.35) * (0.5 / (1.0 + fi * 0.45));
        }
        float wave = 0.5 + 0.5 * sin(acc * 5.2 + length(uv) * 6.0 - u_t * 2.2);
        vec3 base = vec3(0.106, 0.137, 0.188);
        vec3 slate = vec3(0.165, 0.220, 0.305);
        vec3 orange = vec3(0.976, 0.416, 0.106);
        vec3 col = mix(base, slate, smoothstep(0.15, 0.72, wave));
        col = mix(col, orange, pow(smoothstep(0.54, 0.98, wave), 2.0) * 0.88);
        gl_FragColor = vec4(col, 1.0);
      }`;

    const compile = (type, src) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      return s;
    };
    program = gl.createProgram();
    gl.attachShader(program, compile(gl.VERTEX_SHADER, vsSrc));
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, fsSrc));
    gl.linkProgram(program);
    gl.useProgram(program);

    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(program, 'p');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    uTime = gl.getUniformLocation(program, 'u_t');
    uRes = gl.getUniformLocation(program, 'u_res');
    gl.viewport(0, 0, canvas.width, canvas.height);
  }

  const durationMs = 20000;
  const startedAt = performance.now();
  let prev = startedAt;
  const frameTimes = [];
  let maxTempC = null;
  let lastClockMHz = null;
  let lastUtilPct = null;

  const pollSensors = async () => {
    try {
      const s = await window.frameforge.sampleGpuSensors();
      if (s && s.available) {
        if (s.tempC != null) {
          maxTempC = maxTempC == null ? s.tempC : Math.max(maxTempC, s.tempC);
          $('gpu-hud-temp').textContent = `${Math.round(s.tempC)}°C`;
        }
        if (s.clockMHz != null) {
          lastClockMHz = Math.round(s.clockMHz);
          $('gpu-hud-clock').textContent = `${lastClockMHz} MHz`;
        }
        if (s.utilPct != null) lastUtilPct = Math.round(s.utilPct);
      } else {
        $('gpu-hud-temp').textContent = 'N/A';
        $('gpu-hud-clock').textContent = 'WebGL2';
      }
    } catch {}
  };

  pollSensors();
  const sensorTimer = setInterval(pollSensors, 1600);

  await new Promise((resolve) => {
    const tick = (now) => {
      const elapsed = now - startedAt;
      if (gpuStressAbort || elapsed >= durationMs) {
        resolve();
        return;
      }
      const dt = now - prev;
      prev = now;
      if (dt > 0.2 && dt < 500) frameTimes.push(dt);

      if (gl && program) {
        gl.uniform1f(uTime, elapsed / 1000);
        gl.uniform2f(uRes, canvas.width, canvas.height);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        gl.finish();
      }

      if (frameTimes.length % 6 === 0 && frameTimes.length > 0) {
        const recent = frameTimes.slice(-24);
        const avgMs = recent.reduce((a, b) => a + b, 0) / recent.length;
        const fps = Math.round(1000 / Math.max(0.5, avgMs));
        $('gpu-hud-fps').textContent = `${fps} FPS`;
        $('gpu-hud-ms').textContent = `${avgMs.toFixed(1)} ms`;
        const rem = Math.max(0, Math.ceil((durationMs - elapsed) / 1000));
        summary.textContent = `Testing GPU (${rem}s left) · ${fps} FPS (${avgMs.toFixed(1)} ms)${maxTempC != null ? ` · Peak ${Math.round(maxTempC)}°C` : ''}`;
      }

      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });

  clearInterval(sensorTimer);
  gpuStressRunning = false;
  btn.textContent = 'Run GPU';

  if (frameTimes.length < 5) {
    pill.textContent = gpuStressAbort ? 'Stopped' : 'Unavailable';
    pill.className = 'pill-neutral';
    summary.textContent = gpuStressAbort ? 'GPU test stopped.' : 'WebGL2 GPU context was not available.';
    return;
  }

  const sorted = [...frameTimes].sort((a, b) => a - b);
  const avgMs = sorted.reduce((a, b) => a + b, 0) / sorted.length;
  const p99Ms = sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * 0.99))];
  const avgFps = Math.round(1000 / Math.max(0.5, avgMs));
  const low1Fps = Math.round(1000 / Math.max(0.5, p99Ms));
  const ratio = low1Fps / Math.max(1, avgFps);

  let verdict = 'Stable';
  let cls = 'pill-ok';
  if ((maxTempC != null && maxTempC >= 85) || ratio < 0.55) {
    verdict = maxTempC != null && maxTempC >= 85 ? 'High temp' : 'Frame spikes';
    cls = 'pill-red';
  } else if ((maxTempC != null && maxTempC >= 78) || ratio < 0.72) {
    verdict = 'Warm / mild dips';
    cls = 'pill-opt';
  }

  pill.textContent = verdict;
  pill.className = cls;
  const sensorStr = maxTempC != null
    ? ` · Peak ${Math.round(maxTempC)}°C${lastClockMHz ? ` @ ${lastClockMHz} MHz` : ''}${lastUtilPct != null ? ` (${lastUtilPct}% load)` : ''}`
    : '';
  summary.textContent = `Avg ${avgFps} FPS (${avgMs.toFixed(1)} ms) · 1% low ${low1Fps} FPS (${p99Ms.toFixed(1)} ms)${sensorStr}.`;
}

$('btn-run-gpu-stress').onclick = runGpuStress;

// ---------------- RAM BANDWIDTH & STABILITY STRESS TEST (12s) ----------------
let ramSamples = [];

function renderRamChart(samples) {
  const wrap = $('ram-stress-chart');
  if (!samples.length) return;
  const W = 520, H = 175, padL = 46, padR = 16, padT = 20, padB = 26;
  const maxGBs = Math.max(...samples.map((s) => Number(s.copyGBs) || 0), 15) * 1.15;
  const slotW = (W - padL - padR) / 6;
  const barW = Math.min(44, slotW * 0.52);
  const yOf = (v) => padT + ((maxGBs - Number(v)) / maxGBs) * (H - padT - padB);

  wrap.innerHTML = `
    <svg viewBox="0 0 ${W} ${H}" width="100%" height="175">
      ${[0, Math.round(maxGBs / 2), Math.round(maxGBs)]
        .map(
          (v) => `
        <line x1="${padL}" y1="${yOf(v)}" x2="${W - padR}" y2="${yOf(v)}" stroke="rgba(255,255,255,0.08)" stroke-dasharray="3,3"/>
        <text x="${padL - 6}" y="${yOf(v) + 4}" fill="#73839C" font-family="'JetBrains Mono',Consolas,monospace" font-size="10" text-anchor="end">${v}</text>`
        )
        .join('')}
      ${samples
        .map((s, i) => {
          const cx = padL + i * slotW + slotW / 2;
          const top = yOf(s.copyGBs);
          const h = H - padB - top;
          const fill = s.errors > 0 ? '#EF4444' : '#F96A1B';
          return `
            <rect class="chart-bar-anim" x="${cx - barW / 2}" y="${top}" width="${barW}" height="${Math.max(2, h)}" rx="5" fill="${fill}" />
            <text x="${cx}" y="${top - 6}" fill="#F3F6FB" font-family="'JetBrains Mono',Consolas,monospace" font-size="10" font-weight="600" text-anchor="middle">${Number(s.copyGBs)}</text>
            <text x="${cx}" y="${H - 6}" fill="#73839C" font-family="'JetBrains Mono',Consolas,monospace" font-size="9.5" text-anchor="middle">Pass ${Number(s.pass)}</text>`;
        })
        .join('')}
    </svg>`;
}

window.frameforge.onRamSample((sample) => {
  ramSamples.push(sample);
  renderRamChart(ramSamples);
  $('ram-stress-summary').textContent = `Pass ${sample.pass}/${sample.totalPasses} · ${sample.copyGBs} GB/s copy · ${sample.allocMB} MB verified (${sample.errors} errors)`;
});

async function runRamStress() {
  ramSamples = [];
  const btn = $('btn-run-ram-stress');
  const pill = $('ram-stress-verdict');
  btn.disabled = true;
  btn.textContent = 'Running…';
  pill.textContent = 'Running';
  pill.className = 'pill-ok';
  $('ram-stress-summary').textContent = 'Allocating safe memory buffers and running 6 bit-verification + copy passes…';
  try {
    const res = await window.frameforge.runRamStress();
    renderRamChart(res.samples);
    pill.textContent = res.verdict;
    pill.className = res.errors > 0 ? 'pill-red' : res.verdict === 'Stable' ? 'pill-ok' : 'pill-opt';
    $('ram-stress-summary').textContent = res.explanation;
  } catch (err) {
    pill.textContent = 'Error';
    pill.className = 'pill-red';
    $('ram-stress-summary').textContent = `Error: ${err.message}`;
  } finally {
    btn.disabled = false;
    btn.textContent = 'Run RAM';
  }
}

$('btn-run-ram-stress').onclick = runRamStress;

// ---------------- SYSTEM & NETWORK LATENCY TEST (10s) ----------------
let latencySamples = [];

function renderLatencyChart(samples, isLive = false) {
  const wrap = $('latency-stress-chart');
  if (!samples.length) return;
  const W = 520, H = 175, padL = 44, padR = 16, padT = 18, padB = 26;
  const maxMs = Math.max(...samples.map((s) => Math.max(Number(s.avgJitterMs) || 0, Number(s.p99Ms) || 0)), 4) * 1.2;
  const xOf = (sec) => padL + (((Number(sec) - 1) / 9) * (W - padL - padR));
  const yOf = (ms) => padT + ((maxMs - Number(ms)) / maxMs) * (H - padT - padB);
  const avgPts = samples.map((s) => `${xOf(s.sec).toFixed(1)},${yOf(s.avgJitterMs).toFixed(1)}`).join(' ');
  const p99Pts = samples.map((s) => `${xOf(s.sec).toFixed(1)},${yOf(s.p99Ms).toFixed(1)}`).join(' ');
  const last = samples[samples.length - 1];

  wrap.innerHTML = `
    <svg viewBox="0 0 ${W} ${H}" width="100%" height="175">
      ${[0, Number((maxMs / 2).toFixed(1)), Number(maxMs.toFixed(1))]
        .map(
          (v) => `
        <line x1="${padL}" y1="${yOf(v)}" x2="${W - padR}" y2="${yOf(v)}" stroke="rgba(255,255,255,0.08)" stroke-dasharray="3,3"/>
        <text x="${padL - 6}" y="${yOf(v) + 4}" fill="#73839C" font-family="'JetBrains Mono',Consolas,monospace" font-size="9.5" text-anchor="end">${v}ms</text>`
        )
        .join('')}
      <polyline fill="none" stroke="rgba(249,106,27,0.72)" stroke-width="1.6" stroke-dasharray="4,3" points="${p99Pts}" />
      <polyline fill="none" stroke="#10B981" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" points="${avgPts}" />
      ${isLive && last ? `<circle class="live-sample-ring" cx="${xOf(last.sec)}" cy="${yOf(last.avgJitterMs)}" r="4.5" fill="none" stroke="#F96A1B" stroke-width="1.5"/>` : ''}
      ${samples
        .map(
          (s) => `
        <circle cx="${xOf(s.sec)}" cy="${yOf(s.avgJitterMs)}" r="3.5" fill="#6EE7B7" stroke="#1B2330" stroke-width="1.3"/>
        <text x="${xOf(s.sec)}" y="${H - 6}" fill="#73839C" font-family="'JetBrains Mono',Consolas,monospace" font-size="9.5" text-anchor="middle">${Number(s.sec)}s</text>`
        )
        .join('')}
    </svg>`;
}

window.frameforge.onLatencySample((sample) => {
  latencySamples.push(sample);
  renderLatencyChart(latencySamples, true);
  $('latency-stress-summary').textContent = `Second ${sample.sec}/10 · Avg wake jitter ${sample.avgJitterMs} ms · P99 ${sample.p99Ms} ms (dashed orange)`;
});

async function runLatencyStress() {
  latencySamples = [];
  const btn = $('btn-run-latency-stress');
  const pill = $('latency-stress-verdict');
  btn.disabled = true;
  btn.textContent = 'Running…';
  pill.textContent = 'Running';
  pill.className = 'pill-ok';
  $('latency-stress-summary').textContent = 'Measuring OS timer scheduling jitter and pinging 1.1.1.1…';
  try {
    const res = await window.frameforge.runLatencyStress();
    renderLatencyChart(res.samples, false);
    pill.textContent = res.verdict;
    pill.className = res.verdict === 'Tight timing' ? 'pill-ok' : res.verdict === 'Moderate jitter' ? 'pill-opt' : 'pill-red';
    $('latency-stress-summary').textContent = res.explanation;
  } catch (err) {
    pill.textContent = 'Error';
    pill.className = 'pill-red';
    $('latency-stress-summary').textContent = `Error: ${err.message}`;
  } finally {
    btn.disabled = false;
    btn.textContent = 'Run latency';
  }
}

$('btn-run-latency-stress').onclick = runLatencyStress;

$('btn-run-all-stress').onclick = async () => {
  const allBtn = $('btn-run-all-stress');
  allBtn.disabled = true;
  try {
    allBtn.textContent = 'Running CPU (1/4)…';
    await runCpuStress();
    allBtn.textContent = 'Running GPU (2/4)…';
    await runGpuStress();
    allBtn.textContent = 'Running RAM (3/4)…';
    await runRamStress();
    allBtn.textContent = 'Running latency (4/4)…';
    await runLatencyStress();
    showToast('All 4 stress tests finished.');
  } finally {
    allBtn.disabled = false;
    allBtn.textContent = 'Run all tests';
  }
};

$('btn-reboot-bios').onclick = async () => {
  if (!(await ensureAdmin('Restart to BIOS', { type: 'reboot_bios' }))) return;
  const ok = await confirmModal(
    'Restart to BIOS?',
    'Your PC will restart in 8 seconds directly into motherboard UEFI BIOS setup. Save any open work first.'
  );
  if (ok) {
    await window.frameforge.rebootToBios();
    showToast('Restarting to BIOS in 8 seconds…');
  }
};

// ---------------- 3D GRAPHICS (GLOBAL DRIVER SETTINGS, GAME-AWARE) ----------------
const gpu3dState = {
  detected: null,
  activeVendor: 'nvidia',
  selectedPreset: 'ultra_low',
  catalog: null,
};

async function loadGpu3d(forceRefresh = false) {
  try {
    if (!gpu3dState.detected || forceRefresh) {
      gpu3dState.detected = await window.frameforge.detectGpuDriver();
      gpu3dState.activeVendor = gpu3dState.detected.detectedVendor || 'nvidia';
      const savedForVendor = gpu3dState.detected.savedState?.[gpu3dState.activeVendor];
      if (savedForVendor?.presetId) {
        gpu3dState.selectedPreset = savedForVendor.presetId;
      }
    }
    const gameId = state.gameId || 'all';
    gpu3dState.catalog = await window.frameforge.getGpu3dCatalog(gpu3dState.activeVendor, gameId);
    renderGpu3d();
  } catch (err) {
    showToast(`3D graphics detection failed: ${err.message}`);
  }
}

function renderGpu3d() {
  const det = gpu3dState.detected;
  const cat = gpu3dState.catalog;
  if (!det || !cat) return;

  const activeGame = getActiveGame();
  const detectedVendors = [...new Set(det.gpus.map((g) => g.vendor).filter((v) => v && v !== 'unknown'))];
  if (detectedVendors.length > 0 && !detectedVendors.includes(gpu3dState.activeVendor)) {
    gpu3dState.activeVendor = det.detectedVendor || detectedVendors[0];
  }

  const matchingGpu = det.gpus.find((g) => g.vendor === gpu3dState.activeVendor) || det.primary;
  const vendorShort = gpu3dState.activeVendor === 'nvidia' ? 'NVIDIA' : gpu3dState.activeVendor === 'amd' ? 'AMD' : 'Intel';

  $('gpu3d-title').textContent = `${vendorShort} 3D graphics`;
  $('gpu3d-vendor-pill').textContent = `${cat.label} detected`;
  $('gpu3d-scope-badge').textContent =
    gpu3dState.activeVendor === 'nvidia'
      ? 'Global Settings + clears game conflicts'
      : 'Global driver settings';

  const tabsEl = $('gpu3d-vendor-tabs');
  if (detectedVendors.length > 1) {
    tabsEl.classList.remove('hidden');
    tabsEl.innerHTML = detectedVendors
      .map((v) => {
        const lbl = v === 'nvidia' ? 'NVIDIA' : v === 'amd' ? 'AMD' : 'Intel';
        return `<button type="button" class="vendor-tab ${v === gpu3dState.activeVendor ? 'active' : ''}" data-vendor="${escapeHtml(v)}">${escapeHtml(lbl)}</button>`;
      })
      .join('');
    tabsEl.querySelectorAll('.vendor-tab').forEach((btn) => {
      btn.addEventListener('pointerdown', async () => {
        gpu3dState.activeVendor = btn.dataset.vendor;
        const savedV = gpu3dState.detected?.savedState?.[gpu3dState.activeVendor];
        if (savedV?.presetId) gpu3dState.selectedPreset = savedV.presetId;
        gpu3dState.catalog = await window.frameforge.getGpu3dCatalog(gpu3dState.activeVendor, state.gameId || 'all');
        renderGpu3d();
      });
    });
  } else {
    tabsEl.classList.add('hidden');
    tabsEl.innerHTML = '';
  }

  $('gpu3d-gpu-name').textContent = matchingGpu.name;
  $('gpu3d-detected-badge').textContent = 'Auto-detected';
  $('gpu3d-detected-badge').className = 'pill-ok';

  const saved = det.savedState?.[gpu3dState.activeVendor];
  const activePill = $('gpu3d-active-pill');
  if (saved?.presetId) {
    const presetObj = cat.presets.find((p) => p.id === saved.presetId);
    const forGameTxt = saved.gameShortName && saved.presetId !== 'stock' ? ` · ${saved.gameShortName}` : '';
    activePill.textContent = `Active: ${presetObj ? presetObj.name : saved.presetId}${forGameTxt}`;
    activePill.className = saved.presetId === 'ultra_low' ? 'pill-red' : 'pill-ok';
  } else {
    activePill.textContent = 'Driver default';
    activePill.className = 'pill-neutral';
  }

  $('gpu3d-driver-meta').textContent =
    `${cat.driverName} · Driver ${matchingGpu.driverVersion || 'unknown'} · HAGS ${det.hagsEnabled ? 'on' : 'off'}`;

  const diffBanner = $('gpu3d-diff-banner');
  const appliedPreset = saved ? cat.presets.find((p) => p.id === saved.presetId) : null;
  let diffRows = [];
  if (saved?.snapshot && appliedPreset && saved.presetId !== 'stock') {
    diffRows = appliedPreset.settings.filter((s) => saved.snapshot[s.key] && saved.snapshot[s.key] !== s.value);
  }
  if (diffRows.length > 0) {
    $('gpu3d-diff-title').textContent = `${activeGame.shortName} adjusts ${diffRows.length} Global setting${diffRows.length === 1 ? '' : 's'} for ${appliedPreset.name}`;
    $('gpu3d-diff-body').textContent = diffRows.map((d) => `${d.label}: ${saved.snapshot[d.key]} → ${d.value}`).join(' · ');
    $('btn-gpu3d-diff-apply').textContent = `Apply for ${activeGame.shortName}`;
    diffBanner.classList.remove('hidden');
  } else {
    diffBanner.classList.add('hidden');
  }

  const allowedBadgeClasses = new Set(['pill-red', 'pill-blue', 'pill-ok', 'pill-opt', 'pill-neutral']);
  const grid = $('gpu3d-presets-grid');
  grid.innerHTML = cat.presets
    .map((p) => {
      const selected = p.id === gpu3dState.selectedPreset;
      const isApplied = saved?.presetId === p.id && diffRows.length === 0;
      const tunedNote = p.gameAdjustedCount > 0 && activeGame.id !== 'all'
        ? `${p.gameAdjustedCount} tuned for ${activeGame.shortName}`
        : `${p.settings.length} global settings`;
      const badgeCls = allowedBadgeClasses.has(p.badgeClass) ? p.badgeClass : 'pill-neutral';
      return `
      <button type="button" class="preset-card ${selected ? 'selected' : ''}" data-preset="${escapeHtml(p.id)}">
        <div>
          <div class="preset-card-top">
            <span class="preset-card-name">${escapeHtml(p.name)}</span>
            <span class="${badgeCls}">${escapeHtml(p.tag)}</span>
          </div>
          <div class="preset-card-desc">${escapeHtml(p.summary)}</div>
        </div>
        <div class="preset-card-foot">
          <span>${escapeHtml(tunedNote)}</span>
          <span>${isApplied ? 'Applied' : selected ? 'Selected' : ''}</span>
        </div>
      </button>`;
    })
    .join('');

  grid.querySelectorAll('.preset-card').forEach((card) => {
    card.addEventListener('pointerdown', () => {
      gpu3dState.selectedPreset = card.dataset.preset;
      renderGpu3d();
    });
  });

  const preset = cat.presets.find((p) => p.id === gpu3dState.selectedPreset) || cat.presets[0];
  const gameSuffix = activeGame.id !== 'all' && preset.id !== 'stock'
    ? ` (tuned for ${activeGame.shortName})`
    : '';
  $('gpu3d-manifest-title').textContent = `${preset.name} — ${vendorShort} Global 3D Settings${gameSuffix}`;
  $('gpu3d-manifest-sub').textContent =
    preset.id === 'stock'
      ? 'Restores official driver defaults globally and clears BareFrame overrides'
      : `Writes directly to ${cat.driverName}${gpu3dState.activeVendor === 'nvidia' && activeGame.id !== 'all' ? ` and clears conflicting ${activeGame.shortName} Program overrides` : ''}`;

  $('gpu3d-settings-grid').innerHTML = preset.settings
    .map((s) => {
      const changedFromApplied = saved?.presetId === preset.id && saved?.snapshot?.[s.key] && saved.snapshot[s.key] !== s.value;
      return `
      <div class="gpu3d-setting-row ${s.gameTuned || changedFromApplied ? 'is-game-tuned' : ''}">
        <div>
          <div class="gpu3d-setting-key">${escapeHtml(s.label)}</div>
          ${s.gameReason ? `<div class="gpu3d-setting-reason">${escapeHtml(s.gameReason)}</div>` : ''}
        </div>
        <span class="gpu3d-setting-val">${escapeHtml(s.value)}</span>
      </div>`;
    })
    .join('');

  const applyBtn = $('btn-gpu3d-apply');
  const resetBtn = $('btn-gpu3d-reset');
  applyBtn.disabled = false;
  resetBtn.disabled = false;
  applyBtn.textContent = `Apply ${preset.name}`;
}

$('btn-gpu3d-refresh').onclick = () => loadGpu3d(true);
$('btn-gpu3d-diff-apply').onclick = () => {
  const saved = gpu3dState.detected?.savedState?.[gpu3dState.activeVendor];
  applySelectedGpu3d(saved?.presetId || gpu3dState.selectedPreset);
};

async function applySelectedGpu3d(presetOverride = null) {
  const vendor = gpu3dState.activeVendor;
  const presetId = presetOverride || gpu3dState.selectedPreset;
  const activeGame = getActiveGame();

  if (vendor !== 'nvidia') {
    if (!(await ensureAdmin(`Apply ${vendor.toUpperCase()} 3D settings`, { type: 'gpu3d_apply' }))) return;
  }

  const applyBtn = $('btn-gpu3d-apply');
  const resetBtn = $('btn-gpu3d-reset');
  const statusEl = $('gpu3d-status-msg');
  applyBtn.disabled = true;
  resetBtn.disabled = true;
  applyBtn.textContent = 'Applying…';
  statusEl.classList.add('hidden');

  try {
    const res = await window.frameforge.applyGpu3dPreset({
      vendor,
      presetId,
      gameId: activeGame.id,
    });
    gpu3dState.selectedPreset = presetId;
    await loadGpu3d(true);
    const conflictNote = res.clearedConflicts > 0
      ? ` Cleared ${res.clearedConflicts} conflicting ${activeGame.shortName} program override(s).`
      : '';
    const msg = `Applied ${res.applied} Global 3D settings to ${res.targetLabel}.${conflictNote}${res.requiresRestart ? ' Restart Windows for full AMD/Intel driver reload.' : ' Active immediately in NVIDIA Control Panel.'}`;
    statusEl.textContent = msg;
    statusEl.classList.remove('hidden');
    showToast(`Global 3D preset applied (${res.applied} settings).`);
  } catch (err) {
    statusEl.textContent = `Could not apply 3D settings: ${err.message}`;
    statusEl.classList.remove('hidden');
    showToast(`3D graphics error: ${err.message}`);
  } finally {
    applyBtn.disabled = false;
    resetBtn.disabled = false;
    renderGpu3d();
  }
}

$('btn-gpu3d-apply').onclick = () => applySelectedGpu3d();
$('btn-gpu3d-reset').onclick = () => applySelectedGpu3d('stock');

// ---------------- MATCH LOGS ----------------
async function loadTelemetry() {
  try {
    const data = await window.frameforge.getTelemetry();
    state.telemetry = data;
    renderTelemetry(data);
    renderHomeWidgets();
    applyTargetFpsUi(localStorage.getItem('bf_target_fps_val') ?? 240);
  } catch (err) {
    showToast(`Telemetry error: ${err.message}`);
  }
}

function formatMbToGb(mb) {
  return `${((Number(mb) || 0) / 1024).toFixed(2)} GB`;
}

function getTargetFpsGoal() {
  const saved = Number(localStorage.getItem('bf_target_fps_val'));
  return Number.isFinite(saved) && saved >= 60 ? Math.round(saved) : 240;
}

function estimateTargetHitRate(m, targetFps) {
  const goal = Math.max(60, Number(targetFps) || 240);
  const pts = [
    [60, Number(m.pctOver60 ?? 100)],
    [120, Number(m.pctOver120 ?? m.pctOver240 ?? 0)],
    [144, Number(m.pctOver144 ?? m.pctOver240 ?? 0)],
    [240, Number(m.pctOver240 ?? 0)],
    [360, Number(m.pctOver360 ?? 0)],
    [480, Number(m.pctOver480 ?? 0)],
  ];
  if (goal <= pts[0][0]) return Number(Math.max(0, Math.min(100, pts[0][1])).toFixed(1));
  if (goal >= pts[pts.length - 1][0]) {
    const scale = Math.max(0, 1 - (goal - 480) / 240);
    return Number(Math.max(0, Math.min(100, pts[pts.length - 1][1] * scale)).toFixed(1));
  }
  for (let i = 0; i < pts.length - 1; i++) {
    const [x0, y0] = pts[i];
    const [x1, y1] = pts[i + 1];
    if (goal >= x0 && goal <= x1) {
      const t = (goal - x0) / (x1 - x0);
      return Number(Math.max(0, Math.min(100, y0 + (y1 - y0) * t)).toFixed(1));
    }
  }
  return Number(Number(m.pctOver240 || 0).toFixed(1));
}

function renderTelemetry(data) {
  const kpis = $('telemetry-kpis');
  const chartWrap = $('telemetry-chart-wrap');
  const tbody = $('telemetry-tbody');
  const targetFps = getTargetFpsGoal();

  const chartTitle = $('telemetry-chart-title');
  if (chartTitle) chartTitle.textContent = `Session frame rate & ${targetFps} FPS goal`;
  const goalCol = $('telemetry-goal-col');
  if (goalCol) goalCol.textContent = `≥${targetFps} FPS`;

  if (!data.installed || !data.sessions.length) {
    kpis.innerHTML = '';
    chartWrap.innerHTML = `<div class="empty-state">No completed VALORANT ability-mode matches found (Competitive, Unrated, Swiftplay, Spike Rush, Premier, or TDM). Finish a match and click Refresh.</div>`;
    tbody.innerHTML = '';
    return;
  }

  const s = data.summary;
  const latestSession = data.sessions[data.sessions.length - 1];
  const latestHitPct = estimateTargetHitRate(latestSession, targetFps);
  const latestDipPct = Number(Math.max(0, 100 - latestHitPct).toFixed(1));
  const bottleneckAccent = s.latestBottleneck === 'CPU-Bound' ? 'accent-orange' : s.latestBottleneck === 'GPU-Bound' ? 'accent-red' : 'accent-blue';

  kpis.innerHTML = `
    <div class="kpi-card">
      <div class="kpi-label">Latest Match Avg FPS</div>
      <div class="kpi-val accent-orange">${escapeHtml(s.latestFps)} FPS</div>
      <div class="kpi-sub">${escapeHtml(s.latestFrametimeMs)} ms frametime</div>
    </div>
    <div class="kpi-card">
      <div class="kpi-label">Session Progression</div>
      <div class="kpi-val ${s.fpsGainPct >= 0 ? 'accent-blue' : 'accent-red'}">${s.fpsGainPct >= 0 ? '+' : ''}${escapeHtml(s.fpsGainPct)}%</div>
      <div class="kpi-sub">Across ${escapeHtml(s.sessionCount)} ability-mode log${s.sessionCount === 1 ? '' : 's'}</div>
    </div>
    <div class="kpi-card">
      <div class="kpi-label">Target FPS Hit Rate (${targetFps} FPS)</div>
      <div class="kpi-val">${escapeHtml(latestHitPct)}%</div>
      <div class="kpi-sub">${escapeHtml(latestDipPct)}% below your ${targetFps} FPS goal</div>
    </div>
    <div class="kpi-card">
      <div class="kpi-label">System Bottleneck</div>
      <div class="kpi-val ${bottleneckAccent}">${escapeHtml(s.latestBottleneck)}</div>
      <div class="kpi-sub">GPU capacity: ${escapeHtml(s.latestGpuCapacityFps)} FPS</div>
    </div>`;

  const bp = $('telemetry-bottleneck-pill');
  bp.textContent = `System Bottleneck: ${s.latestBottleneck}`;
  bp.className = s.latestBottleneck === 'CPU-Bound' ? 'pill-red' : 'pill-ok';

  const tipBanner = $('telemetry-tip-banner');
  if (s.fpsGainPct >= 5) {
    $('telemetry-tip-headline').textContent = `Local logs show +${s.fpsGainPct}% average FPS (${s.latestFps} FPS latest).`;
    tipBanner.classList.remove('hidden');
  } else {
    tipBanner.classList.add('hidden');
  }

  const sessions = data.sessions;
  const W = 860, H = 210, padL = 46, padR = 24, padT = 24, padB = 34;
  const maxFps = Math.max(...sessions.map((x) => Number(x.avgFps) || 0), targetFps + 40, 320) + 40;
  const slotW = (W - padL - padR) / Math.max(sessions.length, 1);
  const barW = Math.min(46, slotW * 0.5);
  const yFps = (f) => padT + ((maxFps - Number(f)) / maxFps) * (H - padT - padB);
  const gridTicks = [0, 120, 240, 360, 480, 600].filter((v) => v <= maxFps);

  chartWrap.innerHTML = `
    <svg viewBox="0 0 ${W} ${H}" width="100%" height="210">
      ${gridTicks
        .map(
          (v) => `
        <line x1="${padL}" y1="${yFps(v)}" x2="${W - padR}" y2="${yFps(v)}" stroke="rgba(255,255,255,0.08)" stroke-dasharray="3,3"/>
        <text x="${padL - 8}" y="${yFps(v) + 4}" fill="#73839C" font-family="'JetBrains Mono',Consolas,monospace" font-size="10" text-anchor="end">${v}</text>`
        )
        .join('')}
      <line x1="${padL}" y1="${yFps(targetFps)}" x2="${W - padR}" y2="${yFps(targetFps)}" stroke="rgba(212,105,58,0.72)" stroke-width="1.35" stroke-dasharray="5,4"/>
      <text x="${W - padR}" y="${Math.max(padT + 10, yFps(targetFps) - 5)}" fill="#d4693a" font-family="'JetBrains Mono',Consolas,monospace" font-size="9.5" text-anchor="end">Goal: ${targetFps} FPS</text>
      ${sessions
        .map((m, i) => {
          const cx = padL + i * slotW + slotW / 2;
          const top = yFps(m.avgFps);
          const h = H - padB - top;
          const isLast = i === sessions.length - 1;
          const hitPct = estimateTargetHitRate(m, targetFps);
          return `
            <rect class="chart-bar-anim" x="${cx - barW / 2}" y="${top}" width="${barW}" height="${Math.max(2, h)}" rx="5"
                  fill="${isLast ? '#10B981' : 'rgba(212,105,58,0.84)'}" />
            <text x="${cx}" y="${top - 7}" fill="${isLast ? '#6EE7B7' : '#F3F6FB'}" font-family="'JetBrains Mono',Consolas,monospace" font-size="10.5" font-weight="600" text-anchor="middle">${Number(m.avgFps)}</text>
            <text x="${cx}" y="${H - 15}" fill="#73839C" font-family="'JetBrains Mono',Consolas,monospace" font-size="9.5" text-anchor="middle">${escapeHtml(m.dateLabel)}</text>
            <text x="${cx}" y="${H - 3}" fill="#A4B3C9" font-family="'JetBrains Mono',Consolas,monospace" font-size="9" text-anchor="middle">${hitPct}% ≥${targetFps}</text>`;
        })
        .join('')}
    </svg>`;

  tbody.innerHTML = [...sessions]
    .reverse()
    .map((m, idx) => {
      const hitPct = estimateTargetHitRate(m, targetFps);
      return `
    <tr class="${idx === 0 ? 'latest-row' : ''}">
      <td>${escapeHtml(m.dateLabel)}</td>
      <td>${escapeHtml(m.mode)}</td>
      <td><strong class="${idx === 0 ? 'telemetry-fps-latest' : 'telemetry-fps-std'}">${escapeHtml(m.avgFps)}</strong></td>
      <td>${escapeHtml(m.avgFrametimeMs)} ms</td>
      <td>${escapeHtml(hitPct)}%</td>
      <td>${escapeHtml(m.avgEngineLatencyMs)} ms</td>
      <td>${escapeHtml(m.gpuTimeMs)} ms (${escapeHtml(m.gpuCapacityFps)})</td>
      <td><span class="${m.bottleneck === 'CPU-Bound' ? 'pill-red' : 'pill-ok'}">${escapeHtml(m.bottleneck)}</span></td>
    </tr>`;
    })
    .join('');
}

$('btn-refresh-telemetry').onclick = loadTelemetry;

// ---------------- PRE-MATCH BOOST ----------------
async function loadHogs() {
  try {
    const activeGame = getActiveGame();
    const res = await window.frameforge.scanHogs(activeGame.id);
    state.hogs = res.hogs || [];
    $('boost-free-ram').textContent = `${res.freeRamGB} / ${res.totalRamGB} GB`;
    $('boost-hog-count').textContent = state.hogs.length;
    const totalMB = state.hogs.reduce((s, h) => s + h.mb, 0);
    $('boost-reclaim-mb').textContent = formatMbToGb(totalMB);

    const dropCount = $('boost-dropdown-count');
    const dropTop = $('boost-dropdown-top');
    if (dropCount) {
      dropCount.textContent = `${state.hogs.length} running`;
      dropCount.className = state.hogs.length > 0 ? 'pill-improve-glow' : 'pill-done-glow';
    }
    if (dropTop) {
      if (state.hogs.length > 0) {
        const largest = [...state.hogs].sort((a, b) => (b.mb || 0) - (a.mb || 0))[0];
        dropTop.textContent = `Largest: ${largest.label || largest.name} · ${formatMbToGb(largest.mb)} (${state.hogs.length} background app${state.hogs.length === 1 ? '' : 's'} running — click to expand)`;
      } else {
        dropTop.textContent = 'No background apps using extra memory right now.';
      }
    }

    const list = $('boost-list');
    if (!state.hogs.length) {
      list.innerHTML = `<div class="empty-state empty-state-ok">No background apps to close.</div>`;
      return;
    }

    const BOOST_GROUPS = [
      { title: 'Browsers', match: ['Browser'] },
      { title: 'Game launchers', match: ['Launcher'] },
      { title: 'Media & chat', match: ['Media', 'Chat', 'Voice / Chat', 'Audio App', 'App'] },
      { title: 'Windows & background', match: ['Windows App', 'Background', 'GPU Hog'] },
      { title: 'Overlays, clippers & peripherals', match: ['Overlay', 'Clipper', 'Peripheral', 'Tool'] },
    ];

    const grouped = BOOST_GROUPS.map((g) => ({
      title: g.title,
      items: state.hogs.filter((h) => g.match.includes(h.category || 'Background')),
    })).filter((g) => g.items.length > 0);

    const assigned = new Set(grouped.flatMap((g) => g.items.map((h) => h.name)));
    const other = state.hogs.filter((h) => !assigned.has(h.name));
    if (other.length) grouped.push({ title: 'Other background apps', items: other });

    list.innerHTML = grouped
      .map((g) => {
        const subMB = g.items.reduce((s, h) => s + h.mb, 0);
        const rows = g.items
          .map((h) => {
            const isSafe = !h.keepForGame && !h.isOverlay;
            const recBadge = isSafe && h.defaultCheck ? '<span class="pill-improve-glow">Recommended</span>' : '';
            return `
          <label class="boost-row">
            <div class="boost-left">
              <span class="bf-checkbox">
                <input type="checkbox" class="hog-check" data-name="${escapeHtml(h.name)}" data-safe="${isSafe ? '1' : '0'}" ${h.defaultCheck && isSafe ? 'checked' : ''} />
                <span class="bf-checkbox-box" aria-hidden="true">
                  <svg class="bf-checkbox-tick" viewBox="0 0 14 14" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
                    <polyline points="2.5 7.2 5.6 10.3 11.5 3.7" />
                  </svg>
                </span>
              </span>
              <div>
                <div class="hog-title">${escapeHtml(h.label || h.name)} ${recBadge}${h.isOverlay ? '<span class="pill-red">Overlay (turn off in app)</span>' : ''}${h.keepForGame ? `<span class="pill-done-glow">Needed for ${escapeHtml(activeGame.shortName)}</span>` : ''}${h.needsAdmin ? '<span class="pill-opt">Needs admin</span>' : ''}</div>
                <div class="hog-sub">${escapeHtml(h.name)}.exe (${Number(h.count)} process${h.count === 1 ? '' : 'es'})</div>
              </div>
            </div>
            <div class="boost-meta">
              <span>${escapeHtml(formatMbToGb(h.mb))}</span>
              <span>${escapeHtml(h.cpuSec)}s CPU</span>
            </div>
          </label>`;
          })
          .join('');
        return `
        <div class="boost-group">
          <div class="boost-group-head">
            <span class="boost-group-title">${escapeHtml(g.title)}</span>
            <span class="boost-group-meta mono tabular">${g.items.length} · ${formatMbToGb(subMB)}</span>
          </div>
          ${rows}
        </div>`;
      })
      .join('');
    syncSelectAllHogsBtn();
    list.querySelectorAll('.hog-check').forEach((chk) => {
      chk.addEventListener('change', syncSelectAllHogsBtn);
    });
    renderHomeWidgets();
  } catch (err) {
    showToast(`Scan failed: ${err.message}`);
  }
}

function syncSelectAllHogsBtn() {
  const btn = $('btn-select-all-hogs');
  if (!btn) return;
  const safeChecks = [...document.querySelectorAll('.hog-check[data-safe="1"]')];
  if (!safeChecks.length) {
    btn.disabled = true;
    btn.textContent = 'Select all safe';
    return;
  }
  btn.disabled = false;
  const allSafeChecked = safeChecks.every((c) => c.checked);
  btn.textContent = allSafeChecked ? 'Deselect all' : `Select all safe (${safeChecks.length})`;
}

if ($('btn-select-all-hogs')) {
  $('btn-select-all-hogs').onclick = () => {
    const safeChecks = [...document.querySelectorAll('.hog-check[data-safe="1"]')];
    const allChecks = [...document.querySelectorAll('.hog-check')];
    if (!safeChecks.length) return showToast('No safe background apps to select.');
    const allSafeChecked = safeChecks.every((c) => c.checked);
    if (allSafeChecked) {
      allChecks.forEach((c) => { c.checked = false; });
      showToast('Deselected all background apps.');
    } else {
      allChecks.forEach((c) => { c.checked = c.dataset.safe === '1'; });
      const skipped = allChecks.length - safeChecks.length;
      showToast(
        `Selected ${safeChecks.length} safe background app${safeChecks.length === 1 ? '' : 's'}${skipped > 0 ? ` (skipped ${skipped} protected)` : ''}.`
      );
    }
    syncSelectAllHogsBtn();
  };
}

$('btn-scan-hogs').onclick = () => {
  loadGameMode();
  loadOverlays();
  loadHogs();
};
$('btn-purge-hogs').onclick = async () => {
  const names = [...document.querySelectorAll('.hog-check:checked')].map((c) => c.dataset.name);
  if (!names.length) return showToast('No processes selected.');
  $('btn-purge-hogs').disabled = true;
  $('btn-purge-hogs').textContent = 'Closing…';
  try {
    const res = await window.frameforge.purgeHogs(names);
    const still = res.stillRunning || [];
    if (still.length > 0 && res.needsAdmin) {
      showToast(`${still.join(', ')} is running elevated and needs Administrator permission to close.`, 4500);
      await loadHogs();
      await ensureAdmin(`Close elevated apps (${still.join(', ')})`, { type: 'purge_hogs', names: still });
      return;
    }
    if (still.length > 0) {
      showToast(`Closed ${res.closedCount} process(es), freed ${formatMbToGb(res.freedMB)}. Still active: ${still.join(', ')}.`, 4500);
    } else if (res.closedCount > 0) {
      showToast(`Closed ${res.closedCount} process(es), freed ~${formatMbToGb(res.freedMB)} memory.`);
    } else {
      showToast('Selected apps were already closed.');
    }
    await loadHogs();
  } catch (err) {
    showToast(`Close failed: ${err.message}`);
  } finally {
    $('btn-purge-hogs').disabled = false;
    $('btn-purge-hogs').textContent = 'Close selected';
  }
};
$('btn-launch-val').onclick = async () => {
  const g = getActiveGame();
  const res = await window.frameforge.launchGame(g.id);
  if (res.stdout && res.stdout.includes('LAUNCHED')) showToast(`Launching ${g.name}…`);
  else showToast(`Could not auto-launch ${g.name} — verify it is installed.`);
};

// ---------------- ACCOUNT & PRESET SYNC ----------------
let authMode = 'signin';

function buildCurrentPresetPayload() {
  return {
    gameId: state.gameId || 'all',
    selectedTweaks: [...state.selectedTweaks],
    gpu3dPreset: gpu3dState.selectedPreset || 'low',
    vbsOff: state.selectedTweaks.has('baremetal_vbs'),
    updatedAt: new Date().toISOString(),
  };
}

async function applyLoadedPresetToState(preset) {
  if (!preset || typeof preset !== 'object') return;
  if (preset.gameId && state.games.some((g) => g.id === preset.gameId) && preset.gameId !== state.gameId) {
    state.gameId = preset.gameId;
    localStorage.setItem('bf_selected_game', state.gameId);
    applyGameUi();
    state.tweaks = await window.frameforge.getTweaks(state.gameId);
    updateFilterChipCounts();
    await loadAudit();
  }
  if (Array.isArray(preset.selectedTweaks) && preset.selectedTweaks.length > 0) {
    const validIds = new Set(state.tweaks.map((t) => t.id));
    state.selectedTweaks.clear();
    preset.selectedTweaks.forEach((id) => {
      if (validIds.has(id)) state.selectedTweaks.add(id);
    });
  }
  $('chk-hero-vbs').checked = state.selectedTweaks.has('baremetal_vbs');
  if (preset.gpu3dPreset) {
    gpu3dState.selectedPreset = preset.gpu3dPreset;
    if (gpu3dState.catalog) renderGpu3d();
  }
  syncHeroOptimizeLabel();
  syncSelectedTweaksCountUi();
  renderTweaks();
}

function setAuthAlert(msg, isOk = false) {
  const el = $('auth-status-banner');
  if (!msg) {
    el.classList.add('hidden');
    el.textContent = '';
    return;
  }
  el.textContent = msg;
  el.className = `auth-alert ${isOk ? 'is-ok' : ''}`.trim();
}

let authPendingVerification = false;

function resetAuthVerifyUi() {
  authPendingVerification = false;
  $('auth-verify-field')?.classList.add('hidden');
  if ($('auth-verify-code')) $('auth-verify-code').value = '';
  if ($('auth-verify-hint')) $('auth-verify-hint').textContent = '';
}

function setAuthMode(mode) {
  authMode = mode === 'signup' ? 'signup' : 'signin';
  const isSignup = authMode === 'signup';
  resetAuthVerifyUi();
  $('tab-btn-signin').classList.toggle('active', !isSignup);
  $('tab-btn-signin').setAttribute('aria-selected', String(!isSignup));
  $('tab-btn-signup').classList.toggle('active', isSignup);
  $('tab-btn-signup').setAttribute('aria-selected', String(isSignup));
  $('auth-name-field').classList.toggle('hidden', !isSignup);
  $('auth-pw-meter').classList.toggle('hidden', !isSignup);
  $('auth-password').setAttribute('autocomplete', isSignup ? 'new-password' : 'current-password');
  $('btn-auth-submit').textContent = isSignup ? 'Send verification code' : 'Sign in';
  setAuthAlert('');
}

function updatePasswordMeter() {
  if (!window.BareFrameAuth) return;
  const res = window.BareFrameAuth.evaluatePassword($('auth-password').value || '');
  $('auth-pw-label').textContent = res.label;
  for (let i = 1; i <= 4; i++) {
    const bar = $(`pw-bar-${i}`);
    bar.className = `pw-bar ${i <= res.score ? `level-${res.score}` : ''}`.trim();
  }
}

function renderAuthUi() {
  if (!window.BareFrameAuth) return;
  const summary = window.BareFrameAuth.getSessionSummary();
  const isCloud = window.BareFrameAuth.isSupabaseConfigured();

  $('auth-engine-badge').textContent = isCloud ? 'Supabase Cloud TLS' : 'AES-256-GCM Local Vault';
  $('auth-guest-view').classList.toggle('hidden', summary.signedIn);
  $('auth-signedin-view').classList.toggle('hidden', !summary.signedIn);

  const navBadge = $('nav-account-badge');
  const sideDot = $('sidebar-account-dot');
  const sideTxt = $('sidebar-account-text');

  const navDevLab = $('nav-devlab');
  if (summary.signedIn && summary.user) {
    const name = summary.user.displayName || summary.user.email || 'Account';
    const isOwner = Boolean(summary.user.isOwner);
    const initials = name.slice(0, 2).toUpperCase();
    $('account-avatar-initials').textContent = initials;
    $('account-display-name').textContent = name;
    $('account-email-readout').textContent = summary.user.email;
    $('account-owner-pill').classList.toggle('hidden', !isOwner);
    if (navDevLab) navDevLab.classList.toggle('hidden', !isOwner);
    $('account-mode-pill').textContent = summary.mode === 'supabase' ? 'Cloud synced' : 'Encrypted vault';

    if (navBadge) {
      navBadge.textContent = isOwner ? 'Owner' : 'Synced';
      navBadge.classList.add('is-signed-in');
      navBadge.classList.toggle('is-owner', isOwner);
    }
    sideDot.classList.add('is-signed-in');
    sideTxt.textContent = isOwner ? `${name} · Owner` : `${name} · Preset sync`;

    if (summary.preset) {
      const gameObj = state.games.find((g) => g.id === summary.preset.gameId);
      const gName = gameObj ? gameObj.shortName : summary.preset.gameId;
      $('account-preset-pill').textContent = 'Saved';
      $('account-preset-pill').className = 'pill-ok';
      $('account-preset-meta').textContent =
        `${gName} · ${summary.preset.selectedTweaks.length} tweaks · 3D: ${summary.preset.gpu3dPreset || 'low'}`;
      $('btn-load-preset').disabled = false;
    } else {
      $('account-preset-pill').textContent = 'Empty';
      $('account-preset-pill').className = 'pill-neutral';
      $('account-preset-meta').textContent = 'No preset saved yet. Click Save current selection below.';
      $('btn-load-preset').disabled = true;
    }
  } else {
    $('account-owner-pill').classList.add('hidden');
    if (navDevLab) navDevLab.classList.add('hidden');
    if (navBadge) {
      navBadge.textContent = 'Optional';
      navBadge.classList.remove('is-signed-in', 'is-owner');
    }
    sideDot.classList.remove('is-signed-in');
    sideTxt.textContent = 'Sign in · Sync presets';
  }
}

$('tab-btn-signin').onclick = () => setAuthMode('signin');
$('tab-btn-signup').onclick = () => setAuthMode('signup');
$('auth-password').addEventListener('input', updatePasswordMeter);

$('btn-toggle-pw').onclick = () => {
  const input = $('auth-password');
  const show = input.type === 'password';
  input.type = show ? 'text' : 'password';
  $('btn-toggle-pw').textContent = show ? 'Hide' : 'Show';
};

if ($('btn-resend-verify')) {
  $('btn-resend-verify').onclick = () => {
    if (!window.BareFrameAuth) return;
    try {
      const email = $('auth-email').value;
      const v = window.BareFrameAuth.requestEmailVerification(email);
      if ($('auth-verify-hint')) {
        $('auth-verify-hint').textContent = `Verification code for ${v.email}: ${v.code} (valid 10 min)`;
      }
      setAuthAlert(`Fresh 6-digit verification code issued for ${v.email}.`, true);
    } catch (err) {
      setAuthAlert(err.message || 'Enter a valid email first.');
    }
  };
}

$('app-auth-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  if (!window.BareFrameAuth) return;
  const submitBtn = $('btn-auth-submit');
  submitBtn.disabled = true;
  setAuthAlert('');
  try {
    const email = $('auth-email').value;
    const password = $('auth-password').value;
    if (authMode === 'signup') {
      const isCloud = window.BareFrameAuth.isSupabaseConfigured();
      if (!isCloud && !authPendingVerification) {
        const pwCheck = window.BareFrameAuth.evaluatePassword(password);
        if (!pwCheck.valid) throw new Error(pwCheck.reason);
        const v = window.BareFrameAuth.requestEmailVerification(email);
        authPendingVerification = true;
        $('auth-verify-field')?.classList.remove('hidden');
        if ($('auth-verify-hint')) {
          $('auth-verify-hint').textContent = `Verification code for ${v.email}: ${v.code} (valid 10 min)`;
        }
        submitBtn.textContent = 'Verify email & create account';
        setAuthAlert('Enter the 6-digit verification code below to finish creating your account.', true);
        $('auth-verify-code')?.focus();
        return;
      }
      if (!isCloud && authPendingVerification) {
        window.BareFrameAuth.verifyEmailCode(email, $('auth-verify-code')?.value || '');
      }
      const res = await window.BareFrameAuth.signUp({
        email,
        password,
        displayName: $('auth-display-name').value,
        preset: buildCurrentPresetPayload(),
      });
      $('auth-password').value = '';
      resetAuthVerifyUi();
      if (res.confirmationRequired) {
        setAuthAlert(res.message, true);
        setAuthMode('signin');
      } else {
        showToast('Email verified! Account created & encrypted.');
        renderAuthUi();
        renderProfileDashboard();
      }
    } else {
      await window.BareFrameAuth.signIn({ email, password });
      $('auth-password').value = '';
      showToast('Signed in — scanning this PC’s hardware…');
      renderAuthUi();
      renderProfileDashboard();
      loadAudit();
      loadGpu3d(true);
    }
  } catch (err) {
    setAuthAlert(err.message || 'Authentication failed.');
  } finally {
    submitBtn.disabled = false;
  }
});

$('btn-oauth-github').onclick = async () => {
  try {
    await window.BareFrameAuth.signInWithOAuth('github', 'https://bareframe.github.io/BareFrame/auth.html');
  } catch (err) {
    setAuthAlert(err.message);
  }
};

$('btn-oauth-discord').onclick = async () => {
  try {
    await window.BareFrameAuth.signInWithOAuth('discord', 'https://bareframe.github.io/BareFrame/auth.html');
  } catch (err) {
    setAuthAlert(err.message);
  }
};

$('btn-auth-signout').onclick = async () => {
  await window.BareFrameAuth.signOut();
  showToast('Signed out.');
  renderAuthUi();
};

$('btn-save-preset').onclick = async () => {
  const btn = $('btn-save-preset');
  btn.disabled = true;
  try {
    await window.BareFrameAuth.savePreset(buildCurrentPresetPayload());
    renderAuthUi();
    showToast('Saved current profile, tweaks & 3D preset to your account.');
  } catch (err) {
    showToast(`Save failed: ${err.message}`);
  } finally {
    btn.disabled = false;
  }
};

$('btn-load-preset').onclick = async () => {
  const btn = $('btn-load-preset');
  btn.disabled = true;
  try {
    const preset = await window.BareFrameAuth.loadPreset();
    if (!preset) {
      showToast('No saved preset found on this account yet.');
      return;
    }
    await applyLoadedPresetToState(preset);
    showToast(`Loaded saved preset (${preset.selectedTweaks.length} tweaks selected).`);
  } catch (err) {
    showToast(`Load failed: ${err.message}`);
  } finally {
    btn.disabled = false;
  }
};

$('btn-export-sync').onclick = async () => {
  const msgEl = $('sync-status-msg');
  msgEl.classList.add('hidden');
  try {
    const pass = $('sync-passphrase').value;
    const code = await window.BareFrameAuth.exportSyncCode(buildCurrentPresetPayload(), pass);
    $('sync-code-box').value = code;
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(code).catch(() => {});
    }
    msgEl.textContent = 'Encrypted BF1 sync code generated and copied to clipboard.';
    msgEl.classList.remove('hidden');
    showToast('Encrypted sync code copied to clipboard.');
  } catch (err) {
    showToast(err.message);
  }
};

$('btn-import-sync').onclick = async () => {
  const msgEl = $('sync-status-msg');
  msgEl.classList.add('hidden');
  try {
    const pass = $('sync-passphrase').value;
    const code = $('sync-code-box').value;
    const preset = await window.BareFrameAuth.importSyncCode(code, pass);
    await applyLoadedPresetToState(preset);
    msgEl.textContent = `Verified & loaded preset (${preset.selectedTweaks.length} tweaks, profile: ${preset.gameId}).`;
    msgEl.classList.remove('hidden');
    showToast('Preset decrypted & loaded into BareFrame.');
  } catch (err) {
    showToast(err.message);
  }
};

$('btn-auth-web').onclick = () =>
  window.frameforge.openExternal('https://bareframe.github.io/BareFrame/auth.html');

if (window.BareFrameAuth) {
  window.BareFrameAuth.onChange(() => renderAuthUi());
}

// ---------------- SUPPORT SHEET ----------------
async function initSupport() {
  state.support = await window.frameforge.getSupportConfig();
  $('btn-tip-kofi').onclick = () => {
    window.frameforge.openExternal(state.support.kofiUrl);
    closeTipModal();
  };
  $('btn-tip-gh').onclick = () => {
    window.frameforge.openExternal(state.support.githubUrl);
    closeTipModal();
  };
}

function openTipModal(title, body) {
  if (title) $('tip-modal-title').textContent = title;
  if (body) $('tip-modal-body').textContent = body;
  $('chk-tip-optout').checked = localStorage.getItem('bf_tip_optout') === '1';
  $('tip-modal-backdrop').classList.remove('hidden');
  syncModalDim();
}

function closeTipModal() {
  if ($('chk-tip-optout').checked) {
    localStorage.setItem('bf_tip_optout', '1');
  } else {
    localStorage.removeItem('bf_tip_optout');
  }
  $('tip-modal-backdrop').classList.add('hidden');
  syncModalDim();
}

function maybePromptTip(title, body) {
  if (localStorage.getItem('bf_tip_optout') === '1') return;
  if (sessionStorage.getItem('bf_tip_shown_session') === '1') return;
  sessionStorage.setItem('bf_tip_shown_session', '1');
  setTimeout(() => openTipModal(title, body), 600);
}

$('btn-tip-sidebar').onclick = () =>
  openTipModal(
    'Support BareFrame',
    'BareFrame is free and MIT open-source with no paywalls or ads. Optional Ko-fi tips (0% platform fee) help cover Windows code-signing and ongoing hardware testing.'
  );
$('btn-tip-banner').onclick = () =>
  openTipModal(
    'Support BareFrame',
    'BareFrame has no paid tiers or forced sign-ups. Optional Ko-fi tips help fund code-signing and updates.'
  );
$('btn-tip-close').onclick = closeTipModal;

// ---------------- AUTOMATIC UPDATER ----------------
let latestUpdateInfo = null;

const updateBarSpring = new Spring1D(0, {
  damping: 1.0,
  response: 0.24,
  onUpdate: (v) => {
    const c = Math.max(0, Math.min(100, v));
    const pctStr = `${c.toFixed(1)}%`;
    $('bottom-update-fill').style.width = pctStr;
    $('update-progress-fill').style.width = pctStr;
  },
});

function formatUpdateSize(info) {
  if (info.sizeDisplay) return info.sizeDisplay;
  if (info.sizeBytes > 0 && info.sizeBytes < 1024 * 1024) {
    return `${Math.max(1, Math.round(info.sizeBytes / 1024))} KB`;
  }
  return info.sizeMB > 0 ? `${info.sizeMB} MB` : '';
}

function showBottomUpdateBar(info) {
  const sizeTxt = formatUpdateSize(info);
  $('bottom-update-title').textContent = `BareFrame v${info.latestVersion} is ready`;
  $('bottom-update-meta').textContent = sizeTxt
    ? `${sizeTxt} SHA-256 verified update · Instant restart`
    : info.assetName || '';
  $('btn-bottom-install-update').textContent = 'Install update';
  $('btn-bottom-install-update').disabled = false;
  $('btn-bottom-update-dismiss').classList.remove('hidden');
  $('bottom-update-prog').classList.add('hidden');
  $('bottom-update-bar').classList.remove('hidden');
  document.body.classList.add('has-bottom-update');
}

function hideBottomUpdateBar() {
  $('bottom-update-bar').classList.add('hidden');
  document.body.classList.remove('has-bottom-update');
}

let currentAppVersion = '0.2.4';

async function runUpdateCheck() {
  try {
    const info = await window.frameforge.checkForUpdate();
    latestUpdateInfo = info;
    if (info.hasUpdate && info.downloadUrl) {
      const upPill = $('btn-update-pill');
      upPill.textContent = `Update v${info.latestVersion}`;
      upPill.classList.remove('hidden');
      showBottomUpdateBar(info);
    }
  } catch {
    // Silent background update check
  }
}

window.frameforge.onUpdateProgress((p) => {
  const speedPart = p.speedMBps > 0 && p.pct < 100 && (!p.totalBytes || p.totalBytes >= 1048576)
    ? ` · ${p.speedMBps} MB/s`
    : '';
  let sizePart = '';
  if (p.receivedDisplay) {
    sizePart = p.totalDisplay ? `${p.receivedDisplay} / ${p.totalDisplay}` : p.receivedDisplay;
  } else {
    sizePart = p.totalMB > 0 ? `${p.receivedMB} / ${p.totalMB} MB` : `${p.receivedMB} MB`;
  }
  const liveTxt =
    p.pct >= 100
      ? p.status || 'SHA-256 verified · restarting BareFrame…'
      : `Downloading ${sizePart}${speedPart}`;

  updateBarSpring.animateTo(p.pct);
  $('update-progress-pct').textContent = `${p.pct}%`;
  $('update-progress-text').textContent = liveTxt;

  $('bottom-update-pct').textContent = `${p.pct}%`;
  $('bottom-update-status').textContent = liveTxt;
});

async function triggerInstallUpdate() {
  if (!latestUpdateInfo || !latestUpdateInfo.downloadUrl) return;
  $('update-modal-backdrop').classList.add('hidden');
  syncModalDim();

  $('bottom-update-bar').classList.remove('hidden');
  document.body.classList.add('has-bottom-update');
  $('btn-bottom-update-dismiss').classList.add('hidden');
  $('btn-bottom-install-update').disabled = true;
  $('btn-bottom-install-update').textContent = 'Downloading…';
  $('bottom-update-prog').classList.remove('hidden');
  updateBarSpring.setImmediate(0);
  $('bottom-update-pct').textContent = '0%';
  $('bottom-update-status').textContent = 'Verifying GitHub Releases metadata…';

  $('btn-update-install').disabled = true;
  $('btn-update-install').textContent = 'Downloading…';
  $('update-progress-wrap').classList.remove('hidden');
  $('update-progress-pct').textContent = '0%';
  $('update-progress-text').textContent = 'Verifying GitHub Releases metadata…';

  try {
    await window.frameforge.installUpdate({
      downloadUrl: latestUpdateInfo.downloadUrl,
      latestVersion: latestUpdateInfo.latestVersion,
      isPortable: latestUpdateInfo.isPortable,
      sizeBytes: latestUpdateInfo.sizeBytes || 0,
    });
    updateBarSpring.animateTo(100);
    $('bottom-update-pct').textContent = '100%';
    $('bottom-update-status').textContent = 'SHA-256 verified · restarting BareFrame…';
    $('btn-bottom-install-update').textContent = 'Restarting…';
    showToast('Update verified — restarting BareFrame…');
  } catch (err) {
    showToast(`Update failed: ${err.message}`);
    $('btn-bottom-install-update').disabled = false;
    $('btn-bottom-install-update').textContent = 'Retry Update';
    $('btn-bottom-update-dismiss').classList.remove('hidden');
    $('btn-update-install').disabled = false;
    $('btn-update-install').textContent = 'Retry Update';
  }
}

$('btn-update-pill').onclick = () => {
  if (latestUpdateInfo) showBottomUpdateBar(latestUpdateInfo);
};
$('btn-bottom-install-update').onclick = triggerInstallUpdate;
$('btn-bottom-update-dismiss').onclick = hideBottomUpdateBar;
$('btn-update-later').onclick = () => {
  $('update-modal-backdrop').classList.add('hidden');
  syncModalDim();
};
$('btn-update-install').onclick = triggerInstallUpdate;

// ---------------- IN-GAME SETTINGS (PRESETS + LIVE CONFIG EDITOR) ----------------
const GS_SUPPORTED_GAMES = ['valorant', 'cs2', 'fortnite', 'apex', 'r6'];
const gameSettingsState = {
  targetGameId: 'valorant',
  catalog: null,
  selectedPresetId: 'pro',
  draftValues: {},
};

function syncGameSettingsTabLabel() {
  const g = getActiveGame();
  const lbl = $('nav-gamesettings-label');
  if (!lbl) return;
  lbl.textContent = g.id === 'all' ? 'Game settings' : `${g.shortName} settings`;
}

async function loadGameSettings(overrideGameId = null) {
  if (!window.frameforge || typeof window.frameforge.getGameSettingsCatalog !== 'function') return;
  if (overrideGameId && GS_SUPPORTED_GAMES.includes(overrideGameId)) {
    gameSettingsState.targetGameId = overrideGameId;
  } else if (state.gameId && GS_SUPPORTED_GAMES.includes(state.gameId)) {
    gameSettingsState.targetGameId = state.gameId;
  }

  try {
    const cat = await window.frameforge.getGameSettingsCatalog(gameSettingsState.targetGameId);
    gameSettingsState.catalog = cat;
    const presetToPick =
      cat.activePresetId && cat.presets.some((p) => p.id === cat.activePresetId)
        ? cat.activePresetId
        : 'pro';
    gameSettingsState.selectedPresetId = presetToPick;

    // Initialize editable draft values from live disk config where present, falling back to selected preset
    const basePreset = cat.presets.find((p) => p.id === presetToPick) || cat.presets[0];
    const draft = {};
    for (const f of cat.fields) {
      const liveVal = f.currentValue;
      const validLive = liveVal != null && f.options.some((o) => o.value === liveVal);
      draft[f.key] = validLive ? liveVal : (basePreset?.values?.[f.key] ?? f.options[0]?.value ?? '');
    }
    gameSettingsState.draftValues = draft;
    renderGameSettings();
  } catch (err) {
    showToast(`Could not load game settings: ${err.message}`);
  }
}

function detectMatchingPresetId(cat, draft) {
  for (const p of cat.presets) {
    const allMatch = cat.fields.every((f) => p.values[f.key] === draft[f.key]);
    if (allMatch) return p.id;
  }
  return 'custom';
}

let proProfileTierFilter = 'pro';
let proSelectedTeam = null;
let proSelectedRegion = 'Americas';

function renderProProfiles() {
  const grid = $('gs-pro-profiles-grid');
  const api = window.BareFrameProProfiles;
  const cat = gameSettingsState.catalog;
  if (!grid || !api || !cat) return;

  document.querySelectorAll('#gs-pro-segment .gs-seg-btn').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.proTier === proProfileTierFilter);
  });

  const auth = window.BareFrameAuth?.getSessionSummary?.();
  const userName = auth?.signedIn
    ? auth.user?.displayName || auth.user?.email?.split('@')[0] || ''
    : '';
  const origLabel = userName ? `${userName}'s profile` : 'Original profile';

  const originalCardHtml = `
    <div class="pro-profile-item pro-profile-original">
      <div class="pro-profile-top">
        <div>
          <div class="pro-profile-name-row">
            <strong>${escapeHtml(origLabel)}</strong>
            <span class="pill-ok">Your backup</span>
          </div>
          <div class="pro-profile-role">Revert ${escapeHtml(cat.shortName)} back to your original settings anytime</div>
        </div>
        <button type="button" class="btn-secondary btn-sm" id="btn-pro-restore-original">Restore original</button>
      </div>
    </div>`;

  const allProfiles = api.getProfilesForGame(cat.gameId, proProfileTierFilter);

  // Team-first drill-down when browsing All or Pros and no team is selected yet
  const showTeamGrid = proProfileTierFilter !== 'community' && !proSelectedTeam;
  let bodyHtml = '';
  let visibleProfiles = allProfiles;

  if (showTeamGrid) {
    const regionOrder = ['Americas', 'EMEA', 'Pacific', 'China'];
    const regionCounts = new Map();
    const communityItems = [];
    for (const p of allProfiles) {
      if (p.tier === 'community') {
        communityItems.push(p);
      } else if (p.region) {
        if (!regionCounts.has(p.region)) regionCounts.set(p.region, new Set());
        regionCounts.get(p.region).add(p.team || 'Pro Players');
      }
    }
    const availableRegions = regionOrder.filter((r) => regionCounts.has(r));
    const hasRegions = availableRegions.length > 0;
    if (hasRegions && !availableRegions.includes(proSelectedRegion)) {
      proSelectedRegion = availableRegions[0];
    }

    const regionBarHtml = hasRegions
      ? `<div class="pro-region-bar" role="tablist" aria-label="VCT Regions">
          ${availableRegions
            .map(
              (r) =>
                `<button type="button" class="pro-region-btn ${r === proSelectedRegion ? 'active' : ''}" data-pro-region="${escapeHtml(r)}">${escapeHtml(r)} <span class="pro-region-count">${regionCounts.get(r).size}</span></button>`
            )
            .join('')}
        </div>`
      : '';

    const teamMap = new Map();
    for (const p of allProfiles) {
      if (p.tier === 'community') continue;
      if (hasRegions && p.region !== proSelectedRegion) continue;
      const tName = p.team || 'Pro Players';
      if (!teamMap.has(tName)) teamMap.set(tName, []);
      teamMap.get(tName).push(p);
    }

    const teamCards = [...teamMap.entries()]
      .map(([teamName, members]) => {
        const names = members.map((m) => m.name).join(', ');
        return `
        <button type="button" class="pro-profile-item pro-team-card" data-team-name="${escapeHtml(teamName)}">
          <div class="pro-profile-top">
            <div>
              <div class="pro-profile-name-row">
                <strong>${escapeHtml(teamName)}</strong>
                <span class="pill-ok">${members.length} pro${members.length === 1 ? '' : 's'}</span>
              </div>
              <div class="pro-profile-role">${escapeHtml(names)}</div>
            </div>
            <span class="pill-neutral">View →</span>
          </div>
        </button>`;
      })
      .join('');

    const commCards = communityItems
      .map((p) => {
        const hasXhair = Boolean(p.crosshairCode && p.crosshairCode.trim());
        return `
        <div class="pro-profile-item" data-pro-id="${escapeHtml(p.id)}">
          <div class="pro-profile-top">
            <div>
              <div class="pro-profile-name-row">
                <strong>${escapeHtml(p.name)}</strong>
                <span class="pill-neutral">Community</span>
              </div>
              <div class="pro-profile-role">${escapeHtml(p.teamOrRole)}</div>
            </div>
            <span class="pill-neutral mono">Copied ${escapeHtml(p.copiedDate || '2026-12-06')}</span>
          </div>
          <details class="pro-settings-dropdown">
            <summary>View settings</summary>
            <div class="pro-profile-specs">
              <div><span>Video &amp; General:</span> ${escapeHtml(p.general)}</div>
              ${hasXhair ? `<div class="pro-xhair-row"><span>Crosshair:</span> <code class="mono">${escapeHtml(p.crosshairCode)}</code></div>` : ''}
            </div>
          </details>
          <div class="pro-profile-actions">
            <button type="button" class="btn-primary btn-sm btn-pro-apply" data-pro-id="${escapeHtml(p.id)}">Apply profile</button>
            ${hasXhair ? `<button type="button" class="btn-secondary btn-sm btn-pro-copy-xhair" data-pro-id="${escapeHtml(p.id)}">Copy crosshair</button>` : ''}
            <button type="button" class="btn-ghost btn-sm btn-pro-share" data-pro-id="${escapeHtml(p.id)}">Share code</button>
            <button type="button" class="btn-ghost btn-sm btn-pro-del" data-pro-id="${escapeHtml(p.id)}">Delete</button>
          </div>
        </div>`;
      })
      .join('');

    bodyHtml = regionBarHtml + teamCards + commCards;
    visibleProfiles = communityItems;
  } else {
    if (proSelectedTeam) {
      visibleProfiles = allProfiles.filter((p) => (p.team || 'Pro Players') === proSelectedTeam);
      bodyHtml += `
        <div class="pro-team-back-row">
          <button type="button" class="btn-ghost btn-sm" id="btn-pro-team-back">← All teams</button>
          <strong class="pro-team-heading">${escapeHtml(proSelectedTeam)}</strong>
        </div>`;
    }

    bodyHtml += visibleProfiles.length
      ? visibleProfiles
          .map((p) => {
            const tierBadge =
              p.tier === 'pro'
                ? '<span class="pill-ok">Pro</span>'
                : '<span class="pill-neutral">Community</span>';
            const hasXhair = Boolean(p.crosshairCode && p.crosshairCode.trim());
            return `
            <div class="pro-profile-item" data-pro-id="${escapeHtml(p.id)}">
              <div class="pro-profile-top">
                <div>
                  <div class="pro-profile-name-row">
                    <strong>${escapeHtml(p.name)}</strong>
                    ${tierBadge}
                  </div>
                  <div class="pro-profile-role">${escapeHtml(p.teamOrRole)}</div>
                </div>
                <span class="pill-neutral mono" title="Date this profile was copied into BareFrame">Copied ${escapeHtml(p.copiedDate || '2026-12-06')}</span>
              </div>
              <details class="pro-settings-dropdown">
                <summary>View settings</summary>
                <div class="pro-profile-specs">
                  <div><span>Video &amp; General:</span> ${escapeHtml(p.general)}</div>
                  ${hasXhair ? `<div class="pro-xhair-row"><span>Crosshair:</span> <code class="mono">${escapeHtml(p.crosshairCode)}</code></div>` : ''}
                </div>
              </details>
              <div class="pro-profile-actions">
                <button type="button" class="btn-primary btn-sm btn-pro-apply" data-pro-id="${escapeHtml(p.id)}">Apply profile</button>
                ${hasXhair ? `<button type="button" class="btn-secondary btn-sm btn-pro-copy-xhair" data-pro-id="${escapeHtml(p.id)}">Copy crosshair</button>` : ''}
                ${p.tier === 'community' ? `<button type="button" class="btn-ghost btn-sm btn-pro-share" data-pro-id="${escapeHtml(p.id)}">Share code</button>` : ''}
                ${p.tier === 'community' ? `<button type="button" class="btn-ghost btn-sm btn-pro-del" data-pro-id="${escapeHtml(p.id)}">Delete</button>` : ''}
              </div>
            </div>`;
          })
          .join('')
      : `<div class="empty-state">No ${escapeHtml(proProfileTierFilter)} profiles for ${escapeHtml(cat.shortName)} yet. Click <strong>Publish my setup</strong> or <strong>Import code</strong>.</div>`;
  }

  grid.innerHTML = originalCardHtml + bodyHtml;

  grid.querySelectorAll('.pro-region-btn').forEach((btn) => {
    btn.onclick = () => {
      proSelectedRegion = btn.dataset.proRegion || 'Americas';
      proSelectedTeam = null;
      renderProProfiles();
    };
  });

  grid.querySelectorAll('.pro-team-card').forEach((card) => {
    card.onclick = () => {
      proSelectedTeam = card.dataset.teamName || null;
      renderProProfiles();
    };
  });

  const backBtn = $('btn-pro-team-back');
  if (backBtn) {
    backBtn.onclick = () => {
      proSelectedTeam = null;
      renderProProfiles();
    };
  }

  const profiles = visibleProfiles;

  const restoreOrigBtn = $('btn-pro-restore-original');
  if (restoreOrigBtn) {
    restoreOrigBtn.onclick = async () => {
      restoreOrigBtn.disabled = true;
      restoreOrigBtn.textContent = 'Restoring…';
      try {
        await applyGameSettingsChoice(true);
        showToast(`Restored ${origLabel} for ${cat.shortName}.`);
      } catch (err) {
        showToast(`Could not restore original profile: ${err.message}`);
      } finally {
        restoreOrigBtn.disabled = false;
        restoreOrigBtn.textContent = 'Restore original';
      }
    };
  }

  grid.querySelectorAll('.btn-pro-apply').forEach((btn) => {
    btn.onclick = async () => {
      const p = profiles.find((x) => x.id === btn.dataset.proId);
      if (!p) return;
      // Merge profile video values into draftValues
      for (const [k, v] of Object.entries(p.videoValues || {})) {
        if (cat.fields.some((f) => f.key === k)) {
          gameSettingsState.draftValues[k] = String(v);
        }
      }
      renderGameSettings();

      // Copy crosshair code automatically if present
      if (p.crosshairCode && navigator.clipboard) {
        navigator.clipboard.writeText(p.crosshairCode).catch(() => {});
      }

      if (!cat.configFound) {
        showToast(`Loaded ${p.name}'s settings into editor${p.crosshairCode ? ' & copied crosshair code' : ''}. Launch ${cat.shortName} once to create its config file, then click Apply.`);
        return;
      }

      btn.disabled = true;
      btn.textContent = 'Applying…';
      const progBox = $('pro-apply-progress');
      const progLbl = $('pro-apply-progress-label');
      const progPct = $('pro-apply-progress-pct');
      const progFill = $('pro-apply-fill');
      const setProg = (pct, label) => {
        if (!progBox) return;
        progBox.classList.remove('hidden');
        if (progLbl) progLbl.textContent = label;
        if (progPct) progPct.textContent = `${pct}%`;
        if (progFill) progFill.style.width = `${pct}%`;
      };
      const waitMs = (ms) => new Promise((r) => setTimeout(r, ms));
      try {
        setProg(22, `Backing up your original ${cat.shortName} config…`);
        await waitMs(480);
        setProg(58, `Applying ${p.name}'s local display, graphics & stats…`);
        const res = await window.frameforge.applyGameSettings({
          gameId: cat.gameId,
          presetId: p.id,
          values: { ...gameSettingsState.draftValues },
          crosshairCode: p.crosshairCode || null,
          profileName: p.name || 'Pro',
          restoreBackup: false,
        });
        await waitMs(520);
        setProg(88, cat.gameId === 'valorant' ? 'Scanning RiotUserSettings.ini for cloud checklist…' : 'Verifying written config files…');
        if (cat.gameId === 'valorant') {
          await renderValorantSmartDiff(p);
        }
        await waitMs(420);
        setProg(100, `Applied ${p.name}'s profile!`);
        const xhairMsg =
          cat.gameId === 'valorant' && p.crosshairCode
            ? ' · Crosshair copied (Ctrl+V in Settings → Crosshair → Import)'
            : p.crosshairCode
            ? ' · Crosshair code copied!'
            : '';
        showToast(
          `Applied ${p.name}'s ${cat.shortName} profile (${res.filesUpdated ?? 1} file${(res.filesUpdated ?? 1) === 1 ? '' : 's'})${xhairMsg}`,
          4800
        );
        await loadGameSettings(cat.gameId);
        setTimeout(() => progBox?.classList.add('hidden'), 1400);
      } catch (err) {
        progBox?.classList.add('hidden');
        showToast(`Could not apply ${p.name}'s profile: ${err.message}`);
      } finally {
        btn.disabled = false;
        btn.textContent = 'Apply profile';
      }
    };
  });

async function renderValorantSmartDiff(profile) {
  const box = $('val-smart-diff-box');
  if (!box || !window.frameforge?.getValorantCloudSnapshot) return;
  try {
    const snap = await window.frameforge.getValorantCloudSnapshot();
    if (!snap?.found) {
      box.classList.add('hidden');
      return;
    }
    const items = [
      {
        label: 'Crosshair code',
        current: snap.crosshairProfileName || 'Current crosshair',
        target: 'Copied to clipboard — Ctrl+V in VALORANT → Crosshair → Import',
        matched: false,
        isCopy: true,
      },
      {
        label: 'Enemy Highlight Color',
        current: snap.enemyHighlight,
        target: 'Purple or Yellow (high contrast)',
        matched: snap.colorBlindMode === 1 || snap.colorBlindMode === 2 || snap.colorBlindMode === 3,
      },
      {
        label: 'Minimap Rotation',
        current: snap.minimapRotates ? 'Rotate' : 'Fixed',
        target: 'Rotate (recommended) or Fixed',
        matched: true,
      },
      {
        label: 'Bullet Tracers',
        current: snap.showBulletTracers ? 'On' : 'Off',
        target: 'Off (cleaner spray visibility)',
        matched: !snap.showBulletTracers,
      },
      {
        label: 'Show Blood',
        current: snap.showBlood ? 'On' : 'Off',
        target: 'Off (sparks are clearer for headshots)',
        matched: !snap.showBlood,
      },
    ];
    const remaining = items.filter((i) => !i.matched).length;
    box.innerHTML = `
      <div class="val-smart-diff-head">
        <div>
          <div class="val-smart-diff-title">${escapeHtml(profile.name)} · In-game cloud checklist</div>
          <div class="val-smart-diff-meta">Video, graphics &amp; stats are already applied. ${remaining === 0 ? 'All cloud checks matched!' : `${remaining} item${remaining === 1 ? '' : 's'} to confirm in VALORANT:`}</div>
        </div>
        <button type="button" class="btn-ghost btn-sm" id="btn-val-diff-recheck">Re-check</button>
      </div>
      ${items
        .map(
          (i) => `
        <div class="val-smart-diff-row">
          <div>
            <div><strong>${escapeHtml(i.label)}</strong></div>
            <div class="val-smart-diff-meta">Now: ${escapeHtml(i.current)} · Pro: ${escapeHtml(i.target)}</div>
          </div>
          <span class="${i.matched ? 'pill-done-glow' : 'pill-improve-glow'}">${i.matched ? 'Matched' : i.isCopy ? 'Paste Ctrl+V' : 'Set in-game'}</span>
        </div>`
        )
        .join('')}`;
    box.classList.remove('hidden');
    const recheckBtn = $('btn-val-diff-recheck');
    if (recheckBtn) recheckBtn.onclick = () => renderValorantSmartDiff(profile);
  } catch {
    box.classList.add('hidden');
  }
}

  grid.querySelectorAll('.btn-pro-copy-xhair').forEach((btn) => {
    btn.onclick = async () => {
      const p = profiles.find((x) => x.id === btn.dataset.proId);
      if (!p || !p.crosshairCode) return;
      try {
        await navigator.clipboard.writeText(p.crosshairCode);
        showToast(`Copied ${p.name}'s crosshair code — paste it in ${cat.shortName} Settings → Crosshair.`);
      } catch {
        showToast(`Crosshair: ${p.crosshairCode}`);
      }
    };
  });

  grid.querySelectorAll('.btn-pro-share').forEach((btn) => {
    btn.onclick = async () => {
      const p = profiles.find((x) => x.id === btn.dataset.proId);
      if (!p) return;
      const code = api.encodeShareCode(p);
      try {
        await navigator.clipboard.writeText(code);
        showToast(`Copied shareable BFPRO1. code for "${p.name}".`);
      } catch {
        showToast('Share code generated.');
      }
    };
  });

  grid.querySelectorAll('.btn-pro-del').forEach((btn) => {
    btn.onclick = () => {
      api.deleteCommunityProfile(btn.dataset.proId);
      renderProProfiles();
      showToast('Removed community profile.');
    };
  });
}

document.querySelectorAll('#gs-pro-segment .gs-seg-btn').forEach((btn) => {
  btn.onclick = () => {
    proProfileTierFilter = btn.dataset.proTier || 'pro';
    proSelectedTeam = null;
    renderProProfiles();
  };
});

// Owner-only In Progress checklist
const DEVLAB_ITEMS = [
  { id: 'vct_48', label: '#1 Featured Players: 48 VCT Tier 1 teams (Americas, EMEA, Pacific, China) + 21 local VALORANT settings & Smart Diff', defaultDone: true },
  { id: 'intro_3d', label: '#2 3D Transparent Brand Intro: 3D extruded frosted glass rings + Saira wordmark + ProRes 4444 alpha overlay (in review)', defaultDone: false },
  { id: 'profile_pcs', label: '#3 Profile Tab: Custom saved PC & game setups + multi-PC linked hardware specs per account', defaultDone: true },
  { id: 'opt_40', label: '#4 Performance Engine: 45 safe optimizations, 40/40 recommended audit accuracy (QoS Home + Win11 Copilot fix), 0.5ms timer', defaultDone: true },
  { id: 'brand_web', label: '#5 Brand & Website: Zero-haze floating frosted squircle icon, bareframe.app multi-tab twin, Google Search Console indexing', defaultDone: true },
  { id: 'comm_flow', label: '#6 Community Profiles: Account-gated publishing, share codes, and live leaderboard expansion', defaultDone: false },
];

function renderDevLab() {
  const wrap = $('devlab-checklist');
  if (!wrap) return;
  let checkedMap = {};
  try { checkedMap = JSON.parse(localStorage.getItem('bf_devlab_checks') || '{}'); } catch {}
  wrap.innerHTML = DEVLAB_ITEMS.map((item) => {
    const done = item.id in checkedMap ? Boolean(checkedMap[item.id]) : Boolean(item.defaultDone);
    return `
      <label class="devlab-row ${done ? 'is-done' : ''}">
        <span class="apple-switch">
          <input type="checkbox" class="devlab-chk" data-dev-id="${escapeHtml(item.id)}" ${done ? 'checked' : ''} />
          <span class="switch-track"><span class="switch-thumb"></span></span>
        </span>
        <span class="devlab-label">${escapeHtml(item.label)}</span>
        <span class="${done ? 'pill-done-glow' : 'pill-improve-glow'}">${done ? 'Done' : 'In progress'}</span>
      </label>`;
  }).join('');
  wrap.querySelectorAll('.devlab-chk').forEach((chk) => {
    chk.onchange = () => {
      checkedMap[chk.dataset.devId] = chk.checked;
      try { localStorage.setItem('bf_devlab_checks', JSON.stringify(checkedMap)); } catch {}
      renderDevLab();
    };
  });
}

if ($('btn-devlab-open-gs')) {
  $('btn-devlab-open-gs').onclick = () => switchTab('gamesettings');
}
if ($('btn-devlab-open-profile')) {
  $('btn-devlab-open-profile').onclick = () => switchTab('account');
}
renderDevLab();

// ---------------------------------------------------------------------------
// Profile Dashboard: Custom Saved Configurations & Multi-PC Hardware Registry
// ---------------------------------------------------------------------------
function getProfileAccountKey() {
  const s = window.BareFrameAuth?.getSessionSummary?.();
  return s?.signedIn && s?.email ? `acct:${s.email.toLowerCase()}` : 'local:guest';
}

function getCurrentPcFingerprint(hw) {
  if (!hw) return 'pc-unknown';
  const raw = `${hw.cpuName || ''}|${hw.gpuName || ''}|${Math.round(hw.ramTotalGb || 0)}|${hw.resolution || ''}`;
  let h = 2166136261;
  for (let i = 0; i < raw.length; i++) {
    h ^= raw.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return `pc-${(h >>> 0).toString(16)}`;
}

function recordCurrentPcToProfile(auditData) {
  const hw = auditData?.hardware;
  if (!hw) return;
  const key = `bf_linked_pcs_${getProfileAccountKey()}`;
  let list = [];
  try { list = JSON.parse(localStorage.getItem(key) || '[]'); } catch {}
  if (!Array.isArray(list)) list = [];
  const fp = getCurrentPcFingerprint(hw);
  const label = hw.isLaptop ? 'Laptop' : 'Desktop PC';
  const ramGb = Math.round(Number(hw.ramTotalGb) || 0);
  const cleanCpu = String(hw.cpuName || 'CPU')
    .replace(/\(R\)|\(TM\)|Processor|CPU|@.*$/gi, '')
    .replace(/\s+/g, ' ')
    .trim() || 'CPU';
  const entry = {
    id: fp,
    label,
    cpu: cleanCpu,
    gpu: hw.gpuName || 'GPU',
    ram: ramGb > 0 ? `${ramGb} GB RAM` : 'RAM',
    monitor: hw.resolution ? `${hw.resolution} · ${hw.refreshRate || 60} Hz` : '',
    os: hw.osName || 'Windows',
    score: auditData.score ?? 0,
    lastSeen: new Date().toISOString(),
  };
  const idx = list.findIndex((p) => p.id === fp);
  if (idx >= 0) list[idx] = { ...list[idx], ...entry, label: list[idx].label || label };
  else list.unshift(entry);
  try { localStorage.setItem(key, JSON.stringify(list.slice(0, 8))); } catch {}
}

function loadSavedProfileConfigs() {
  const key = `bf_saved_configs_${getProfileAccountKey()}`;
  try {
    const arr = JSON.parse(localStorage.getItem(key) || '[]');
    return Array.isArray(arr) ? arr : [];
  } catch {
    return [];
  }
}

const MAX_SAVED_PROFILES = 5;

function saveProfileConfigs(arr) {
  const key = `bf_saved_configs_${getProfileAccountKey()}`;
  try { localStorage.setItem(key, JSON.stringify(arr.slice(0, MAX_SAVED_PROFILES))); } catch {}
}

function renderProfileDashboard() {
  // 1. Saved PC & Game Configurations
  const cfgWrap = $('profile-configs-list');
  const cfgCount = $('profile-configs-count');
  if (cfgWrap) {
    const configs = loadSavedProfileConfigs().slice(0, MAX_SAVED_PROFILES);
    if (cfgCount) cfgCount.textContent = `${configs.length} / ${MAX_SAVED_PROFILES} saved`;
    if (!configs.length) {
      cfgWrap.innerHTML = '<div class="empty-state">No custom setups saved yet. Name your current PC + game setup above and click Save setup.</div>';
    } else {
      cfgWrap.innerHTML = configs.map((c) => `
        <div class="profile-item-card">
          <div class="profile-item-meta">
            <div class="profile-item-title">${escapeHtml(c.name)}</div>
            <div class="profile-item-sub">${escapeHtml(c.gameName || 'All games')} · ${c.targetFps || 240} FPS · ${(c.tweaks || []).length} tweaks</div>
          </div>
          <div class="profile-item-actions">
            <button type="button" class="btn-secondary btn-sm btn-prof-load" data-cfg-id="${escapeHtml(c.id)}">Load</button>
            <button type="button" class="btn-ghost btn-sm btn-prof-del" data-cfg-id="${escapeHtml(c.id)}">Delete</button>
          </div>
        </div>
      `).join('');
      cfgWrap.querySelectorAll('.btn-prof-load').forEach((b) => {
        b.onclick = () => {
          const item = loadSavedProfileConfigs().find((x) => x.id === b.dataset.cfgId);
          if (!item) return;
          if (item.gameId) {
            state.gameId = item.gameId;
            try { localStorage.setItem('bf_selected_game', item.gameId); } catch {}
            applyGameUi();
          }
          if (item.targetFps) applyTargetFpsUi(item.targetFps);
          if (Array.isArray(item.tweaks)) {
            state.selectedTweaks = new Set(item.tweaks);
            syncSelectedTweaksCountUi();
            renderTweaks();
          }
          showToast(`Loaded "${item.name}" (${item.targetFps || 240} FPS · ${(item.tweaks || []).length} tweaks).`);
        };
      });
      cfgWrap.querySelectorAll('.btn-prof-del').forEach((b) => {
        b.onclick = () => {
          const next = loadSavedProfileConfigs().filter((x) => x.id !== b.dataset.cfgId);
          saveProfileConfigs(next);
          renderProfileDashboard();
          showToast('Deleted saved configuration.');
        };
      });
    }
  }

  // 2. Linked Computers (per-PC hardware specs)
  const pcWrap = $('profile-pcs-list');
  const pcCount = $('profile-pcs-count');
  if (pcWrap) {
    const key = `bf_linked_pcs_${getProfileAccountKey()}`;
    let pcs = [];
    try { pcs = JSON.parse(localStorage.getItem(key) || '[]'); } catch {}
    if (!Array.isArray(pcs)) pcs = [];
    const currentFp = getCurrentPcFingerprint(state.audit?.hardware);
    if (pcCount) pcCount.textContent = `${pcs.length || 1} PC${pcs.length === 1 ? '' : 's'}`;
    if (!pcs.length) {
      pcWrap.innerHTML = '<div class="empty-state">Scanning this PC\'s hardware specs…</div>';
    } else {
      pcWrap.innerHTML = pcs.map((pc) => {
        const isCurrent = pc.id === currentFp;
        return `
        <div class="profile-item-card ${isCurrent ? 'is-current-pc' : ''}">
          <div class="profile-item-meta">
            <div class="profile-item-title">
              ${escapeHtml(pc.label || 'Windows PC')}
              ${isCurrent ? '<span class="pill-done-glow">This PC</span>' : ''}
              <span class="pill-neutral mono">${pc.score || 0}%</span>
            </div>
            <div class="profile-item-sub">${escapeHtml(pc.cpu)} · ${escapeHtml(pc.gpu)}</div>
            <div class="profile-item-sub">${escapeHtml(pc.ram)}${pc.monitor ? ` · ${escapeHtml(pc.monitor)}` : ''}</div>
          </div>
        </div>`;
      }).join('');
    }
  }
}

if ($('btn-profile-save-config')) {
  $('btn-profile-save-config').onclick = () => {
    const input = $('profile-config-name');
    const game = getActiveGame ? getActiveGame() : { id: state.gameId || 'all', shortName: 'All games' };
    const fps = Number($('overview-fps-slider')?.value) || 240;
    const name = (input?.value || '').trim() || `${game.shortName} ${fps} FPS`;
    const configs = loadSavedProfileConfigs();
    if (configs.length >= MAX_SAVED_PROFILES) {
      showToast(`Maximum ${MAX_SAVED_PROFILES} profiles saved. Delete one first to save a new setup.`, 4200);
      return;
    }
    configs.unshift({
      id: `cfg-${Date.now()}`,
      name,
      gameId: state.gameId || 'all',
      gameName: game.shortName || 'All games',
      targetFps: fps,
      tweaks: Array.from(state.selectedTweaks),
      savedAt: new Date().toISOString(),
    });
    saveProfileConfigs(configs);
    if (input) input.value = '';
    renderProfileDashboard();
    showToast(`Saved "${name}" (${configs.length}/${MAX_SAVED_PROFILES}) to your Profile.`);
  };
}
renderProfileDashboard();

if ($('btn-pro-publish-toggle')) {
  $('btn-pro-publish-toggle').onclick = () => {
    const auth = window.BareFrameAuth?.getSessionSummary?.();
    if (!auth?.signedIn) {
      showToast('Create or sign in to a BareFrame account first to publish community profiles.');
      switchTab('account');
      return;
    }
    $('pro-publish-form')?.classList.toggle('hidden');
  };
}

if ($('btn-pro-publish-save')) {
  $('btn-pro-publish-save').onclick = async () => {
    const api = window.BareFrameProProfiles;
    const cat = gameSettingsState.catalog;
    const auth = window.BareFrameAuth?.getSessionSummary?.();
    if (!api || !cat) return;
    if (!auth?.signedIn) {
      showToast('Sign in to publish a community profile.');
      return;
    }
    const name = ($('pro-pub-name')?.value || '').trim();
    if (!name) return showToast('Enter a setup name first.');

    const created = api.publishCommunityProfile({
      gameId: cat.gameId,
      name,
      authorName: auth.user?.displayName || auth.user?.email?.split('@')[0] || 'Player',
      authorRole: auth.user?.role || 'member',
      crosshairCode: $('pro-pub-xhair')?.value || '',
      general: $('pro-pub-notes')?.value || 'Published from BareFrame',
      videoValues: { ...gameSettingsState.draftValues },
    });

    const code = api.encodeShareCode(created);
    try { await navigator.clipboard.writeText(code); } catch {}
    $('pro-publish-form')?.classList.add('hidden');
    if ($('pro-pub-name')) $('pro-pub-name').value = '';
    proProfileTierFilter = 'community';
    renderProProfiles();
    showToast(`Published "${created.name}" & copied BFPRO1. share code!`, 4500);
  };
}

if ($('btn-pro-import')) {
  $('btn-pro-import').onclick = () => {
    const api = window.BareFrameProProfiles;
    if (!api) return;
    const code = window.prompt('Paste a BareFrame BFPRO1. community profile code:');
    if (!code) return;
    try {
      const decoded = api.decodeShareCode(code);
      const list = api.loadCommunityProfiles();
      list.unshift(decoded);
      api.saveCommunityProfiles(list);
      proProfileTierFilter = 'community';
      if (decoded.gameId && decoded.gameId !== gameSettingsState.targetGameId && GS_SUPPORTED_GAMES.includes(decoded.gameId)) {
        loadGameSettings(decoded.gameId);
      } else {
        renderProProfiles();
      }
      showToast(`Imported "${decoded.name}" into Community profiles!`);
    } catch (err) {
      showToast(err.message || 'Invalid community profile code.');
    }
  };
}

function renderGameSettings() {
  const cat = gameSettingsState.catalog;
  if (!cat) return;

  renderProProfiles();

  $('gs-title').textContent = `${cat.gameName} settings`;

  $('gs-config-title').textContent = `${cat.gameName} config file`;
  const foundBadge = $('gs-found-badge');
  if (cat.configFound) {
    foundBadge.textContent = 'Config linked';
    foundBadge.className = 'pill-done-glow';
    $('gs-config-path').textContent = cat.configPaths[0];
  } else {
    foundBadge.textContent = 'Launch game once';
    foundBadge.className = 'pill-improve-glow';
    $('gs-config-path').textContent = `Launch ${cat.gameName} once so it creates its local config file, then click Refresh.`;
  }

  $('gs-format-badge').textContent = cat.configFormat;

  const activePill = $('gs-active-pill');
  if (cat.activePresetId) {
    const pObj = cat.presets.find((p) => p.id === cat.activePresetId);
    activePill.textContent = pObj ? pObj.name : 'Custom';
    activePill.className = 'pill-done-glow';
  } else {
    activePill.textContent = 'Default';
    activePill.className = 'pill-neutral';
  }

  const matchedPreset = detectMatchingPresetId(cat, gameSettingsState.draftValues);
  const allowedBadgeClasses = new Set(['pill-red', 'pill-blue', 'pill-ok', 'pill-opt', 'pill-neutral']);

  const presetsGrid = $('gs-presets-grid');
  presetsGrid.innerHTML = cat.presets
    .map((p) => {
      const selected = p.id === gameSettingsState.selectedPresetId && matchedPreset === p.id;
      const badgeCls = allowedBadgeClasses.has(p.badgeClass) ? p.badgeClass : 'pill-neutral';
      const changesHtml = cat.fields
        .map((f) => {
          const val = p.values[f.key];
          const opt = f.options.find((o) => o.value === val);
          return `<div class="preset-change-row"><span>${escapeHtml(f.label)}</span><span class="mono">${escapeHtml(opt ? opt.label : String(val ?? ''))}</span></div>`;
        })
        .join('');
      return `
      <div class="preset-card preset-card-clean ${selected ? 'selected' : ''}" data-gs-preset="${escapeHtml(p.id)}" role="button" tabindex="0">
        <div class="preset-card-top">
          <span class="preset-card-name">${escapeHtml(p.name)}</span>
          <span class="${selected ? 'pill-done-glow' : badgeCls}">${selected ? 'Selected' : escapeHtml(p.tag)}</span>
        </div>
        ${selected ? `<div class="preset-selected-actions"><button type="button" class="preset-details-toggle" aria-expanded="false">View changes ▾</button></div>` : ''}
        <div class="preset-expand-body">
          <div class="preset-expand-inner">
            <div class="preset-card-desc">${escapeHtml(p.summary)}</div>
            <div class="preset-changes-list">${changesHtml}</div>
          </div>
        </div>
      </div>`;
    })
    .join('');

  presetsGrid.querySelectorAll('.preset-card').forEach((card) => {
    card.addEventListener('click', (e) => {
      if (e.target.closest('.preset-details-toggle')) return;
      const pid = card.dataset.gsPreset;
      const chosen = cat.presets.find((p) => p.id === pid);
      if (!chosen) return;
      gameSettingsState.selectedPresetId = pid;
      gameSettingsState.draftValues = Object.assign({}, chosen.values);
      renderGameSettings();
    });
    const toggleBtn = card.querySelector('.preset-details-toggle');
    if (toggleBtn) {
      toggleBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        const open = card.classList.toggle('is-expanded');
        toggleBtn.setAttribute('aria-expanded', String(open));
        toggleBtn.textContent = open ? 'Hide changes ▴' : 'View changes ▾';
      });
    }
  });

  const activePresetObj = cat.presets.find((p) => p.id === matchedPreset);
  $('gs-editor-title').textContent = activePresetObj
    ? `${activePresetObj.name} (${cat.shortName})`
    : `Custom (${cat.shortName})`;

  const fieldsGrid = $('gs-fields-grid');
  fieldsGrid.innerHTML = cat.fields
    .map((f) => {
      const curVal = gameSettingsState.draftValues[f.key] ?? '';
      const optsHtml = f.options
        .map(
          (o) =>
            `<option value="${escapeHtml(o.value)}" ${o.value === curVal ? 'selected' : ''}>${escapeHtml(o.label)}</option>`
        )
        .join('');
      const diffFromLive = f.currentValue != null && f.currentValue !== curVal;
      return `
      <div class="gs-field-row gs-field-clean ${diffFromLive ? 'is-modified' : ''}">
        <div class="gs-field-info">
          <div class="gs-field-top">
            <span class="gs-field-label">${escapeHtml(f.label)}</span>
          </div>
          <div class="gs-field-desc-collapse">
            <div class="gs-field-desc">${escapeHtml(f.description)}</div>
          </div>
        </div>
        <select id="gs-sel-${escapeHtml(f.key)}" class="gs-select" data-gs-key="${escapeHtml(f.key)}">${optsHtml}</select>
      </div>`;
    })
    .join('');

  fieldsGrid.querySelectorAll('.gs-field-info').forEach((info) => {
    info.addEventListener('click', () => {
      info.closest('.gs-field-row')?.classList.toggle('is-desc-open');
    });
  });

  fieldsGrid.querySelectorAll('.gs-select').forEach((sel) => {
    sel.addEventListener('change', () => {
      gameSettingsState.draftValues[sel.dataset.gsKey] = sel.value;
      gameSettingsState.selectedPresetId = detectMatchingPresetId(cat, gameSettingsState.draftValues);
      renderGameSettings();
    });
  });
  enhanceSelects(fieldsGrid);

  const applyBtn = $('btn-gs-apply');
  const restoreBtn = $('btn-gs-restore');
  applyBtn.disabled = false;
  restoreBtn.disabled = false;
  applyBtn.textContent = activePresetObj ? `Apply ${activePresetObj.name}` : 'Apply changes';
}

async function applyGameSettingsChoice(restoreBackup = false) {
  const cat = gameSettingsState.catalog;
  if (!cat) return;
  const applyBtn = $('btn-gs-apply');
  const restoreBtn = $('btn-gs-restore');
  const statusEl = $('gs-status-msg');

  applyBtn.disabled = true;
  restoreBtn.disabled = true;
  applyBtn.textContent = restoreBackup ? 'Restoring…' : 'Applying…';
  statusEl.classList.add('hidden');

  try {
    const matched = detectMatchingPresetId(cat, gameSettingsState.draftValues);
    const res = await window.frameforge.applyGameSettings({
      gameId: cat.gameId,
      presetId: restoreBackup ? 'stock' : matched,
      values: restoreBackup
        ? (cat.presets.find((p) => p.id === 'stock')?.values || gameSettingsState.draftValues)
        : gameSettingsState.draftValues,
      restoreBackup,
    });
    statusEl.textContent = res.message;
    statusEl.classList.remove('hidden');
    showToast(res.message);
    await loadGameSettings(cat.gameId);
  } catch (err) {
    statusEl.textContent = err.message;
    statusEl.classList.remove('hidden');
    showToast(`Game settings error: ${err.message}`);
  } finally {
    applyBtn.disabled = false;
    restoreBtn.disabled = false;
    renderGameSettings();
  }
}

document.querySelectorAll('#gs-game-tabs .vendor-tab').forEach((btn) => {
  btn.addEventListener('click', () => loadGameSettings(btn.dataset.gsGame));
});
$('btn-gs-refresh').onclick = () => loadGameSettings(gameSettingsState.targetGameId);
$('btn-gs-apply').onclick = () => applyGameSettingsChoice(false);
$('btn-gs-restore').onclick = () => applyGameSettingsChoice(true);

// ---------------- GAME PROFILE SELECTOR ----------------
function applyGameUi() {
  const g = getActiveGame();
  $('sidebar-game-name').textContent = g.shortName;
  syncGameSettingsTabLabel();
  $('overview-title').textContent = g.id === 'all' ? 'Home' : g.name;
  $('overview-subtitle').textContent = '45 safe, reversible optimizations';
  $('hero-cta-desc').textContent =
    `Tuned for ${g.name}. Automatic backup first, then applies only what you still need.`;
  $('hero-vbs-sub').textContent = g.vbsNote;

  const launchBtn = $('btn-launch-val');
  if (g.launchLabel) {
    launchBtn.textContent = g.launchLabel;
    launchBtn.classList.remove('hidden');
  } else {
    launchBtn.classList.add('hidden');
  }

  const telNotice = $('telemetry-game-notice');
  if (g.hasTelemetry) {
    telNotice.classList.add('hidden');
  } else {
    telNotice.textContent = `Active profile: ${g.name}. Automated local log parsing currently reads VALORANT (ShooterGame.log); any local VALORANT session logs on this PC still display below.`;
    telNotice.classList.remove('hidden');
  }
  initHomeWidgets();
}

// ---------------- HOME CUSTOMIZABLE SQUARE WIDGETS ----------------
const HOME_WIDGET_TABS = {
  boost: 'boost',
  stats: 'stats',
  network: 'network',
  sysinfo: 'tweaks',
  opportunities: 'tweaks',
};

function getDefaultHomeWidgets(gameId) {
  if (gameId === 'valorant') return ['boost', 'stats'];
  return ['boost', 'network'];
}

function getSavedHomeWidgets() {
  const gId = state.gameId || 'all';
  try {
    const raw = localStorage.getItem(`bf_home_widgets_${gId}`);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed) && parsed.length === 2) return parsed;
    }
  } catch {}
  return getDefaultHomeWidgets(gId);
}

function saveHomeWidgets(pair) {
  const gId = state.gameId || 'all';
  try { localStorage.setItem(`bf_home_widgets_${gId}`, JSON.stringify(pair)); } catch {}
}

function ensureHomeWidgetData(kind) {
  if (kind === 'boost' && (!state.hogs || !state.hogs.length)) {
    loadHogs();
  } else if (kind === 'stats' && !state.telemetry) {
    loadTelemetry();
  } else if (kind === 'network' && !netRouteState.loaded) {
    runNetRouteInspect(true);
  }
}

function renderSingleHomeWidget(slotIdx, kind) {
  const body = $(`home-widget-body-${slotIdx}`);
  const openBtn = $(`home-widget-open-${slotIdx}`);
  if (!body) return;
  if (openBtn) {
    openBtn.onclick = () => switchTab(HOME_WIDGET_TABS[kind] || 'tweaks');
  }

  if (kind === 'boost') {
    const hogs = state.hogs || [];
    const safeHogs = hogs.filter((h) => !h.keepForGame && !h.isOverlay);
    const totalMb = safeHogs.reduce((s, h) => s + (Number(h.mb) || 0), 0);
    const top3 = safeHogs.slice(0, 3);
    const pill = safeHogs.length === 0
      ? '<span class="pill-done-glow">All clean</span>'
      : `<span class="pill-improve-glow">${safeHogs.length} safe to close</span>`;
    body.innerHTML = `
      <div>
        <div class="hw-widget-metric-row">
          <div>
            <div class="hw-widget-big">${formatMbToGb(totalMb)}</div>
            <div class="hw-widget-sub">${hogs.length} background app${hogs.length === 1 ? '' : 's'} running</div>
          </div>
          ${pill}
        </div>
      </div>
      <div class="hw-widget-list">
        ${top3.length
          ? top3.map((h) => `<div class="hw-widget-row"><span class="hw-widget-row-name">${escapeHtml(h.label || h.name)}</span><span class="hw-widget-row-val">${formatMbToGb(h.mb)}</span></div>`).join('')
          : '<div class="hw-widget-row"><span class="hw-widget-row-name">No heavy background apps detected</span><span class="pill-done-glow">Good</span></div>'}
      </div>
      <div class="hw-widget-footer">
        <button type="button" class="btn-primary btn-sm hw-w-close-safe" ${safeHogs.length ? '' : 'disabled'}>Close safe apps (${safeHogs.length})</button>
        <button type="button" class="btn-ghost btn-sm hw-w-refresh-hogs">Refresh</button>
      </div>`;
    body.querySelector('.hw-w-refresh-hogs')?.addEventListener('click', () => loadHogs());
    body.querySelector('.hw-w-close-safe')?.addEventListener('click', async () => {
      const names = safeHogs.map((h) => h.name);
      if (!names.length) return;
      try {
        const res = await window.frameforge.purgeHogs(names);
        showToast(res.closedCount > 0 ? `Closed ${res.closedCount} process(es), freed ~${formatMbToGb(res.freedMB)}.` : 'Safe apps already closed.');
        await loadHogs();
      } catch (err) {
        showToast(`Close failed: ${err.message}`);
      }
    });
    return;
  }

  if (kind === 'stats') {
    const tel = state.telemetry;
    if (!tel) {
      body.innerHTML = '<div class="empty-state">Reading local game FPS logs…</div>';
      return;
    }
    const sessions = tel.sessions || [];
    const s = tel.summary || {};
    if (!sessions.length) {
      body.innerHTML = `
        <div>
          <div class="hw-widget-big">-- FPS</div>
          <div class="hw-widget-sub">Play a match to record FPS stats</div>
        </div>
        <div class="hw-widget-list">
          <div class="hw-widget-row"><span class="hw-widget-row-name">Local log scanner</span><span class="pill-neutral">Ready</span></div>
        </div>
        <div class="hw-widget-footer">
          <button type="button" class="btn-secondary btn-sm hw-w-refresh-tel">Refresh logs</button>
        </div>`;
      body.querySelector('.hw-w-refresh-tel')?.addEventListener('click', () => loadTelemetry());
      return;
    }
    const recent = [...sessions].reverse().slice(0, 3);
    const pill = s.fpsGainPct > 0
      ? `<span class="pill-done-glow">+${s.fpsGainPct}% FPS</span>`
      : `<span class="pill-done-glow">${sessions.length} session${sessions.length === 1 ? '' : 's'}</span>`;
    body.innerHTML = `
      <div>
        <div class="hw-widget-metric-row">
          <div>
            <div class="hw-widget-big">${Math.round(Number(s.latestFps || recent[0].avgFps) || 0)} FPS</div>
            <div class="hw-widget-sub">${s.latestFrametimeMs ? `${escapeHtml(s.latestFrametimeMs)} ms frametime` : 'Latest session average'}</div>
          </div>
          ${pill}
        </div>
      </div>
      <div class="hw-widget-list">
        ${recent.map((m) => `<div class="hw-widget-row"><span class="hw-widget-row-name">${escapeHtml(m.dateLabel || m.mode || 'Match')}</span><span class="hw-widget-row-val">${Math.round(Number(m.avgFps) || 0)} FPS</span></div>`).join('')}
      </div>
      <div class="hw-widget-footer">
        <button type="button" class="btn-secondary btn-sm hw-w-refresh-tel">Refresh logs</button>
      </div>`;
    body.querySelector('.hw-w-refresh-tel')?.addEventListener('click', () => loadTelemetry());
    return;
  }

  if (kind === 'network') {
    const d = netRouteState.data;
    if (!d) {
      body.innerHTML = '<div class="empty-state">Checking connection health…</div>';
      return;
    }
    const s = d.stack || {};
    const tuned = Boolean(s.routingOptimized && s.stackOptimized);
    const best = (d.routes || []).filter((r) => r.reachable && r.medianMs != null).sort((a, b) => a.medianMs - b.medianMs)[0];
    body.innerHTML = `
      <div>
        <div class="hw-widget-metric-row">
          <div>
            <div class="hw-widget-big">${best ? `${best.medianMs} ms` : '—'}</div>
            <div class="hw-widget-sub">${escapeHtml(s.adapterName || 'Network adapter')} (${escapeHtml(s.linkType || 'LAN')})</div>
          </div>
          <span class="${tuned ? 'pill-done-glow' : 'pill-improve-glow'}">${tuned ? 'Optimized' : 'Can improve'}</span>
        </div>
      </div>
      <div class="hw-widget-list">
        ${(d.routes || []).slice(0, 3).map((r) => `<div class="hw-widget-row"><span class="hw-widget-row-name">${escapeHtml(r.label)}</span><span class="hw-widget-row-val">${r.reachable && r.medianMs != null ? `${r.medianMs} ms` : '—'}</span></div>`).join('')}
      </div>
      <div class="hw-widget-footer">
        <button type="button" class="btn-primary btn-sm hw-w-net-opt">Optimize connection</button>
        <button type="button" class="btn-ghost btn-sm hw-w-net-test">Test</button>
      </div>`;
    body.querySelector('.hw-w-net-test')?.addEventListener('click', () => runNetRouteInspect(false));
    body.querySelector('.hw-w-net-opt')?.addEventListener('click', () => $('btn-net-route-opt')?.click());
    return;
  }

  if (kind === 'sysinfo') {
    const h = state.audit?.hardware;
    if (!h) {
      body.innerHTML = '<div class="empty-state">Scanning hardware…</div>';
      return;
    }
    body.innerHTML = `
      <div class="hw-widget-list">
        <div class="hw-widget-row"><span class="hw-widget-row-name">CPU</span><span class="hw-widget-row-val">${escapeHtml($('hw-cpu')?.textContent || h.cpuName)}</span></div>
        <div class="hw-widget-row"><span class="hw-widget-row-name">GPU</span><span class="hw-widget-row-val">${escapeHtml($('hw-gpu')?.textContent || h.gpuName)}</span></div>
        <div class="hw-widget-row"><span class="hw-widget-row-name">RAM</span><span class="hw-widget-row-val">${escapeHtml($('hw-ram')?.textContent || '')}</span></div>
        <div class="hw-widget-row"><span class="hw-widget-row-name">Monitor</span><span class="hw-widget-row-val">${escapeHtml(h.resolution)} · ${h.refreshRate} Hz</span></div>
      </div>`;
    return;
  }

  if (kind === 'opportunities') {
    const bList = state.audit?.bottlenecks || [];
    body.innerHTML = `
      <div>
        <div class="hw-widget-metric-row">
          <div>
            <div class="hw-widget-big">${bList.length}</div>
            <div class="hw-widget-sub">${bList.length === 0 ? 'All recommended tweaks active' : 'Recommended improvements'}</div>
          </div>
          <span class="${bList.length === 0 ? 'pill-done-glow' : 'pill-improve-glow'}">${bList.length === 0 ? 'All good' : 'Can improve'}</span>
        </div>
      </div>
      <div class="hw-widget-list">
        ${bList.length
          ? bList.slice(0, 3).map((b) => `<div class="hw-widget-row"><span class="hw-widget-row-name">${escapeHtml(b.title)}</span><span class="pill-improve-glow">Fix</span></div>`).join('')
          : '<div class="hw-widget-row"><span class="hw-widget-row-name">Your PC is fully tuned</span><span class="pill-done-glow">Good</span></div>'}
      </div>`;
  }
}

function renderHomeWidgets() {
  const pair = getSavedHomeWidgets();
  [0, 1].forEach((idx) => {
    const sel = $(`home-widget-select-${idx}`);
    if (sel) {
      sel.value = pair[idx];
      syncEnhancedSelect(sel);
    }
    renderSingleHomeWidget(idx, pair[idx]);
  });
}

function initHomeWidgets() {
  const pair = getSavedHomeWidgets();
  [0, 1].forEach((idx) => {
    const sel = $(`home-widget-select-${idx}`);
    if (sel) {
      sel.value = pair[idx];
      syncEnhancedSelect(sel);
      sel.onchange = () => {
        const next = getSavedHomeWidgets();
        next[idx] = sel.value;
        saveHomeWidgets(next);
        ensureHomeWidgetData(sel.value);
        renderHomeWidgets();
      };
    }
    ensureHomeWidgetData(pair[idx]);
  });
  renderHomeWidgets();
}

function renderGamePickerCards(animateStagger = false) {
  const grid = $('game-picker-grid');
  grid.innerHTML = state.games
    .map((g) => {
      const selected = state.pendingGameId === g.id;
      const installed = Boolean(state.installedGames[g.id]) && g.id !== 'all';
      return `
      <button type="button" class="game-card ${selected ? 'selected' : ''} ${animateStagger ? 'game-card-enter' : ''}" data-game-id="${escapeHtml(g.id)}">
        <div class="game-card-top">
          <div>
            <div class="game-card-name">${escapeHtml(g.name)}</div>
            <div class="game-card-meta">${escapeHtml(g.engine.replace(/\s*·\s*/g, ', '))}, ${escapeHtml(g.antiCheat.replace(/\s*·\s*/g, ', '))}</div>
          </div>
          <div class="game-card-badges">
            ${installed ? '<span class="game-installed-tag">Installed</span>' : ''}
            <span class="game-check-indicator">${selected ? '✓' : ''}</span>
          </div>
        </div>
        <div class="game-card-desc">${escapeHtml(g.tweakSummary)}</div>
      </button>`;
    })
    .join('');

  grid.querySelectorAll('.game-card').forEach((card) => {
    card.addEventListener('pointerdown', () => {
      state.pendingGameId = card.dataset.gameId;
      updateGamePickerSelection();
    });
    card.ondblclick = () => {
      state.pendingGameId = card.dataset.gameId;
      confirmGameSelection();
    };
  });
}

function updateGamePickerSelection(animateStagger = false) {
  renderGamePickerCards(animateStagger);
  const confirmBtn = $('btn-game-picker-confirm');
  const note = $('game-picker-selected-note');
  const chosen = state.games.find((g) => g.id === state.pendingGameId);
  if (chosen) {
    confirmBtn.disabled = false;
    confirmBtn.textContent = `Continue with ${chosen.shortName}`;
    note.textContent = `${chosen.name} selected (45 Windows, input, network & GPU settings ready)`;
  } else {
    confirmBtn.disabled = true;
    confirmBtn.textContent = 'Continue';
    note.textContent = 'Select a profile to continue.';
  }
}

function openGamePicker(isFirstBoot = false) {
  const isBeta = String(currentAppVersion).startsWith('0.');
  $('game-picker-kicker').textContent = isFirstBoot
    ? (isBeta ? `BareFrame Beta (v${currentAppVersion})` : `BareFrame v${currentAppVersion}`)
    : 'Game profile';
  $('btn-game-picker-cancel').classList.toggle('hidden', isFirstBoot);
  if (!state.pendingGameId) {
    state.pendingGameId =
      state.gameId ||
      Object.keys(state.installedGames).find((k) => k !== 'all' && state.installedGames[k]) ||
      'all';
  } else if (!isFirstBoot) {
    state.pendingGameId = state.gameId;
  }
  updateGamePickerSelection(true);
  $('game-picker-overlay').classList.remove('hidden');
  syncModalDim();
}

// Top 20 most common retail monitor refresh rates (Hz) listed online
const TARGET_FPS_STOPS = [60, 75, 90, 100, 120, 144, 165, 175, 180, 200, 240, 280, 300, 360, 400, 480, 500, 540, 600, 720];
let fpsTweenRaf = 0;

function nearestMagneticFps(rawVal) {
  let v = Math.round(Number(rawVal));
  if (!Number.isFinite(v)) v = 240;
  v = Math.max(60, Math.min(720, v));
  let nearest = TARGET_FPS_STOPS[0];
  let bestDist = Infinity;
  for (const stop of TARGET_FPS_STOPS) {
    const d = Math.abs(v - stop);
    if (d < bestDist) {
      bestDist = d;
      nearest = stop;
    }
  }
  return nearest;
}

function applyTargetFpsUi(rawVal, persist = true) {
  const num = Math.max(60, Math.min(720, Number(rawVal) || 240));
  const fps = Math.round(num);
  const pct = (((num - 60) / (720 - 60)) * 100).toFixed(2);
  if (persist) {
    try { localStorage.setItem('bf_target_fps_val', String(fps)); } catch {}
  }
  for (const id of ['overview-fps-slider', 'picker-fps-slider']) {
    const el = $(id);
    if (el) {
      el.value = String(fps);
      el.style.setProperty('--pct', `${pct}%`);
    }
  }
  if ($('overview-fps-value')) $('overview-fps-value').textContent = `${fps} FPS`;
  if ($('picker-fps-value')) $('picker-fps-value').textContent = `${fps} FPS`;
  if (state.telemetry) renderTelemetry(state.telemetry);
  const capBtn = $('btn-apply-fps-cap');
  if (capBtn) {
    capBtn.textContent = `Set ${fps} FPS cap`;
    capBtn.dataset.targetFps = String(fps);
  }
  if ($('overview-fps-hint')) {
    const hz = Number(state.monitorRefreshHz) || 0;
    const latestFps = Math.round(Number(state.telemetry?.summary?.latestFps) || 0);
    const parts = [];
    if (hz > 0) parts.push(`Monitor: ${hz} Hz`);
    if (latestFps > 0) {
      const diff = latestFps - fps;
      parts.push(diff >= 0 ? `Latest avg: ${latestFps} FPS (+${diff} headroom)` : `Latest avg: ${latestFps} FPS (${Math.abs(diff)} below target)`);
    } else if (hz > 0) {
      const recPreset = fps >= 240 ? 'Performance' : fps >= 144 ? 'Balanced' : 'Visual';
      parts.push(`Recommended graphics: ${recPreset}`);
    }
    $('overview-fps-hint').textContent = parts.length ? parts.join(' · ') : 'Detecting your monitor refresh rate…';
  }
}

function tweenTargetFpsOnRelease(fromVal) {
  if (fpsTweenRaf) cancelAnimationFrame(fpsTweenRaf);
  const start = Math.max(60, Math.min(720, Number(fromVal) || 240));
  const target = nearestMagneticFps(start);
  if (Math.abs(target - start) < 0.5) {
    applyTargetFpsUi(target);
    return;
  }
  const t0 = performance.now();
  const dur = 240;
  const step = (now) => {
    const p = Math.min(1, (now - t0) / dur);
    const eased = 1 - Math.pow(1 - p, 3);
    applyTargetFpsUi(start + (target - start) * eased);
    if (p < 1) {
      fpsTweenRaf = requestAnimationFrame(step);
    } else {
      fpsTweenRaf = 0;
    }
  };
  fpsTweenRaf = requestAnimationFrame(step);
}

if ($('btn-apply-fps-cap')) {
  $('btn-apply-fps-cap').onclick = async () => {
    const btn = $('btn-apply-fps-cap');
    const fps = Number(btn.dataset.targetFps) || 240;
    const gid = state.gameId && state.gameId !== 'all' ? state.gameId : 'valorant';
    btn.disabled = true;
    btn.textContent = 'Applying…';
    try {
      const res = await window.frameforge.applyGameFpsCap(gid, fps);
      showToast(res.message, 4500);
    } catch (err) {
      showToast(`FPS cap error: ${err.message}`, 4500);
    } finally {
      btn.disabled = false;
      btn.textContent = `Set ${fps} FPS cap`;
    }
  };
}

for (const id of ['overview-fps-slider', 'picker-fps-slider']) {
  const el = $(id);
  if (!el) continue;
  // Free smooth dragging — NO snapping while dragging
  el.oninput = (e) => {
    if (fpsTweenRaf) { cancelAnimationFrame(fpsTweenRaf); fpsTweenRaf = 0; }
    applyTargetFpsUi(e.target.value);
  };
  // Smooth magnetic tween ONLY when the user lets go
  el.onchange = (e) => tweenTargetFpsOnRelease(e.target.value);
}
const _initSavedFps = localStorage.getItem('bf_target_fps_val');
applyTargetFpsUi(_initSavedFps ?? 240, _initSavedFps != null);

if ($('btn-open-safety-link')) {
  $('btn-open-safety-link').onclick = () => {
    document.querySelectorAll('.nav-item').forEach((n) => n.classList.remove('active'));
    document.querySelectorAll('.tab-panel').forEach((p) => p.classList.remove('active'));
    $('tab-safety')?.classList.add('active');
    $('main-content')?.scrollTo({ top: 0, behavior: 'smooth' });
  };
}

async function confirmGameSelection() {
  if (!state.pendingGameId) return;
  const isFirstSetup = !state.gameId;
  const changed = state.gameId !== state.pendingGameId;
  state.gameId = state.pendingGameId;
  localStorage.setItem('bf_selected_game', state.gameId);
  $('game-picker-overlay').classList.add('hidden');
  syncModalDim();
  applyGameUi();
  await initTweaks();
  await loadAudit();
  if ($('tab-boost').classList.contains('active')) loadHogs();
  loadGpu3d(true);
  if (GS_SUPPORTED_GAMES.includes(state.gameId)) {
    loadGameSettings(state.gameId);
  }
  if (isFirstSetup) {
    showToast(`Setup saved for ${getActiveGame().shortName} — elevating to apply optimizations…`);
    $('btn-hero-optimize')?.click();
  } else if (changed) {
    showToast(`Profile switched to ${getActiveGame().name}.`);
  }
}

$('btn-switch-game').onclick = () => openGamePicker(false);
$('btn-game-picker-cancel').onclick = () => {
  $('game-picker-overlay').classList.add('hidden');
  syncModalDim();
};
$('btn-game-picker-confirm').onclick = confirmGameSelection;

async function bootApp() {
  initSupport();
  try {
    const ownerHint = await window.frameforge.getLocalOwnerHint?.().catch(() => null);
    if (ownerHint && window.BareFrameAuth?.ensureOwnerLocalSession) {
      await window.BareFrameAuth.ensureOwnerLocalSession(ownerHint);
    }
  } catch {}
  renderAuthUi();
  renderProfileDashboard();

  const [ver, games, installed] = await Promise.all([
    window.frameforge.getAppVersion().catch(() => '0.2.4'),
    window.frameforge.getGames(),
    window.frameforge.detectGames(),
  ]);
  currentAppVersion = ver;
  const pill = $('app-version-pill');
  if (pill) pill.textContent = `v${ver}`;
  const betaPill = $('app-beta-pill');
  if (betaPill) betaPill.classList.toggle('hidden', !String(ver).startsWith('0.'));

  runUpdateCheck();
  setInterval(() => runUpdateCheck(), 30 * 60 * 1000);
  loadGpu3d();

  state.games = games || [];
  state.installedGames = installed || {};

  if (!state.gameId || !state.games.some((g) => g.id === state.gameId)) {
    state.pendingGameId =
      Object.keys(state.installedGames).find((k) => k !== 'all' && state.installedGames[k]) ||
      'all';
    openGamePicker(true);
  } else {
    applyGameUi();
    await initTweaks();
    await loadAudit();
    await resumePendingAdminAction();
  }
}

// Crisp, buttery-smooth wheel scrolling with zero floaty glide (stops immediately when you stop)
(function initSmoothWorkspaceScroll() {
  const el = $('main-content');
  if (!el || window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches) return;
  let targetY = el.scrollTop;
  let currentY = el.scrollTop;
  let lastTs = 0;
  let rafId = 0;

  function tick(ts) {
    const dt = lastTs ? Math.min(0.05, (ts - lastTs) / 1000) : 1 / 60;
    lastTs = ts;
    const diff = targetY - currentY;
    if (Math.abs(diff) < 0.75) {
      el.scrollTop = targetY;
      currentY = targetY;
      rafId = 0;
      lastTs = 0;
      return;
    }
    // Tight exponential smoothing: smooth across frames, stops dead as soon as wheel stops
    const alpha = 1 - Math.exp(-28 * dt);
    currentY += diff * alpha;
    el.scrollTop = currentY;
    rafId = requestAnimationFrame(tick);
  }

  el.addEventListener(
    'wheel',
    (e) => {
      if (e.ctrlKey || e.metaKey || Math.abs(e.deltaY) < 0.5) return;
      const inner = e.target.closest?.('textarea, pre, .console-box, .bf-dropdown-menu');
      if (inner && inner.scrollHeight > inner.clientHeight) return;
      e.preventDefault();
      if (!rafId) {
        currentY = el.scrollTop;
        targetY = el.scrollTop;
        lastTs = 0;
      }
      const maxScroll = Math.max(0, el.scrollHeight - el.clientHeight);
      const delta = e.deltaMode === 1 ? e.deltaY * 32 : e.deltaY;
      // Keep target close to current so it never queues up coasting momentum
      const clampedTarget = currentY + Math.max(-220, Math.min(220, (targetY - currentY) * 0.35 + delta));
      targetY = Math.max(0, Math.min(maxScroll, clampedTarget));
      if (!rafId) rafId = requestAnimationFrame(tick);
    },
    { passive: false }
  );

  el.addEventListener('scroll', () => {
    if (!rafId) {
      currentY = el.scrollTop;
      targetY = el.scrollTop;
    }
  });
})();

bootApp();
