/* ==========================================================================
   BareFrame Native Rust (Tauri v2) Bridge
   Maps window.frameforge 1-to-1 onto blazing-fast Rust IPC commands & events.
   ========================================================================== */
(function () {
  const tauri = window.__TAURI__;
  if (!tauri || !tauri.core) {
    console.error('Tauri runtime not detected on window.__TAURI__');
    return;
  }

  const { invoke } = tauri.core;
  const { listen } = tauri.event;
  const appWindow = tauri.window.getCurrentWindow();

  async function call(cmd, args) {
    try {
      return await invoke(cmd, args);
    } catch (err) {
      if (err instanceof Error) throw err;
      throw new Error(typeof err === 'string' ? err : JSON.stringify(err));
    }
  }

  function bindEvent(eventName, cb) {
    let unlistenFn = null;
    let disposed = false;
    listen(eventName, (evt) => {
      if (!disposed) cb(evt.payload);
    }).then((fn) => {
      if (disposed) fn();
      else unlistenFn = fn;
    });
    return () => {
      disposed = true;
      if (unlistenFn) unlistenFn();
    };
  }

  // Enable smooth native OS dragging & double-click maximize on custom titlebar
  window.addEventListener('DOMContentLoaded', () => {
    const titlebar = document.querySelector('.titlebar');
    if (titlebar) {
      titlebar.addEventListener('mousedown', (e) => {
        if (e.button !== 0) return;
        if (e.target.closest('button, a, input, label, .no-drag')) return;
        if (e.detail === 2) {
          appWindow.toggleMaximize();
        } else {
          appWindow.startDragging();
        }
      });
    }
  });

  window.frameforge = {
    minimize: () => appWindow.minimize(),
    maximize: async () => {
      if (await appWindow.isMaximized()) await appWindow.unmaximize();
      else await appWindow.maximize();
    },
    close: () => appWindow.close(),

    getGames: () => call('games_list'),
    detectGames: () => call('games_detect'),

    runAudit: (gameId) => call('audit_run', { gameId: gameId || 'valorant' }),
    getTweaks: (gameId) => call('tweaks_list', { gameId: gameId || 'valorant' }),
    applyTweaks: (ids, gameId) => call('tweaks_apply', { ids: ids || [], gameId: gameId || 'valorant' }),
    revertTweaks: (ids, gameId) => call('tweaks_revert', { ids: ids || [], gameId: gameId || 'valorant' }),
    onTweakLog: (cb) => bindEvent('tweaks:log', cb),
    onTweakProgress: (cb) => bindEvent('tweaks:progress', cb),

    getTelemetry: () => call('telemetry_get'),

    runThrottleTest: () => call('throttle_run'),
    onThrottleSample: (cb) => bindEvent('throttle:sample', cb),
    runRamStress: () => call('stress_ram'),
    onRamSample: (cb) => bindEvent('stress:ramSample', cb),
    sampleGpuSensors: () => call('stress_gpu_sensors'),
    runLatencyStress: () => call('stress_latency'),
    onLatencySample: (cb) => bindEvent('stress:latencySample', cb),

    detectGpuDriver: () => call('gpu3d_detect'),
    getGpu3dCatalog: (vendor, gameId) =>
      call('gpu3d_catalog', { vendor: vendor || 'nvidia', gameId: gameId || 'all' }),
    applyGpu3dPreset: (opts) => call('gpu3d_apply', { opts: opts || {} }),

    getGameSettingsCatalog: (gameId) =>
      call('game_settings_catalog', { gameId: gameId || 'valorant' }),
    applyGameSettings: (opts) => call('game_settings_apply', { opts: opts || {} }),
    applyGameFpsCap: (gameId, targetFps) =>
      call('game_settings_apply_fps_cap', { gameId: gameId || 'valorant', targetFps: Number(targetFps) || 240 }),
    getValorantCloudSnapshot: () => call('game_settings_val_cloud_snapshot'),

    getBiosGuide: (vendor, model) => call('bios_guide', { vendor: vendor || '', model: model || '' }),
    rebootToBios: () => call('bios_reboot'),
    rebootWindows: () => call('system_reboot'),

    scanHogs: (gameId) => call('boost_scan', { gameId: gameId || 'valorant' }),
    purgeHogs: (names) => call('boost_purge', { names: names || [] }),
    launchGame: (gameId) => call('boost_launch_game', { gameId: gameId || 'valorant' }),
    launchValorant: () => call('boost_launch_game', { gameId: 'valorant' }),

    getCleanerStatus: () => call('cleaner_status'),
    runCleaner: (opts) => call('cleaner_run', { opts: opts || {} }),
    benchmarkDns: () => call('dns_benchmark'),
    applyDns: (providerId) => call('dns_apply', { providerId: providerId || 'cloudflare' }),
    inspectNetworkRouting: () => call('net_route_inspect'),
    optimizeNetworkRouting: () => call('net_route_optimize'),
    flushNetworkRoutes: () => call('net_route_flush'),
    pingGameRegions: (gameId) => call('net_region_ping', { gameId: gameId || 'valorant' }),
    findOptimalMtu: () => call('net_mtu_find'),
    applyMtu: (mtu) => call('net_mtu_apply', { mtu }),
    traceGameRoute: (target) => call('net_route_trace', { target }),
    getWarpStatus: () => call('net_warp_status'),
    toggleWarp: (connect) => call('net_warp_toggle', { connect: Boolean(connect) }),

    getGameModeStatus: () => call('gamemode_status'),
    setPrecisionTimer: (enable) => call('gamemode_timer_set', { enable: Boolean(enable) }),
    setAutoWatcher: (enable, gameId) =>
      call('gamemode_watcher_set', { enable: Boolean(enable), gameId: gameId || 'valorant' }),
    setGameModeOptions: (opts) =>
      call('gamemode_set_options', {
        autoCloseHogs: typeof opts?.autoCloseHogs === 'boolean' ? opts.autoCloseHogs : null,
        autoStandbyGuard: typeof opts?.autoStandbyGuard === 'boolean' ? opts.autoStandbyGuard : null,
      }),
    scanGpuOverlays: () => call('gamemode_overlays'),
    onGameModeEvent: (cb) => bindEvent('gamemode:event', cb),

    openBackups: () => call('backups_open'),
    getSupportConfig: () => call('support_config'),
    openExternal: (url) => call('external_open', { url }),

    getAppVersion: () => call('app_version'),
    getLocalOwnerHint: () => call('get_local_owner_hint'),
    takePendingAdminAction: () => call('take_pending_admin_action'),
    relaunchAsAdmin: (pendingAction) =>
      call('system_relaunch_admin', { pendingAction: pendingAction || null }),
    checkForUpdate: () => call('updater_check'),
    installUpdate: (info) => call('updater_install', { info: info || {} }),
    onUpdateProgress: (cb) => bindEvent('updater:progress', cb),
  };
})();
