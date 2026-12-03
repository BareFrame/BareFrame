/* BareFrame Website Account & Preset Sync Page Controller */
(function () {
  'use strict';

  const DEFAULT_SAFE_TWEAK_IDS = [
    'mmcss_scheduler', 'kernel_timer', 'power_plan', 'cpu_idle_states', 'audio_mmcss_lowlat',
    'raw_mouse_input', 'hid_queue_size', 'csrss_priority', 'accessibility_hotkeys', 'usb_power',
    'ethernet_latency', 'tcp_nodelay', 'wifi_antispike', 'nvme_storage',
    'gpu_msi', 'hags_flip_model', 'dxgkrnl_frame_latency', 'user_gaming', 'game_config', 'nvidia_shadowplay',
    'edge_webview_bloat', 'win11_ai_widgets',
    'memory_services', 'defender_exclusions',
  ];

  const $ = (id) => document.getElementById(id);
  let mode = 'signin';

  function setAlert(elId, msg, isOk = false) {
    const el = $(elId);
    if (!el) return;
    if (!msg) {
      el.classList.add('hidden');
      el.textContent = '';
      return;
    }
    el.textContent = msg;
    el.className = `web-alert ${isOk ? 'is-ok' : ''}`.trim();
  }

  function setMode(nextMode) {
    mode = nextMode === 'signup' ? 'signup' : 'signin';
    const isSignup = mode === 'signup';
    $('web-tab-signin').classList.toggle('is-active', !isSignup);
    $('web-tab-signin').setAttribute('aria-selected', String(!isSignup));
    $('web-tab-signup').classList.toggle('is-active', isSignup);
    $('web-tab-signup').setAttribute('aria-selected', String(isSignup));
    $('web-name-group').classList.toggle('hidden', !isSignup);
    $('web-pw-meter').classList.toggle('hidden', !isSignup);
    $('web-auth-password').setAttribute('autocomplete', isSignup ? 'new-password' : 'current-password');
    $('web-auth-submit').textContent = isSignup ? 'Create encrypted account' : 'Sign in';
    setAlert('web-auth-alert', '');
  }

  function updateStrengthMeter() {
    if (!window.BareFrameAuth) return;
    const res = window.BareFrameAuth.evaluatePassword($('web-auth-password').value || '');
    $('web-pw-label').textContent = res.label;
    for (let i = 1; i <= 4; i++) {
      const bar = $(`web-pw-bar-${i}`);
      bar.className = `web-pw-bar ${i <= res.score ? `level-${res.score}` : ''}`.trim();
    }
  }

  function buildPresetFromForm() {
    const vbsOff = $('web-preset-vbs').checked;
    const tweaks = vbsOff ? [...DEFAULT_SAFE_TWEAK_IDS, 'baremetal_vbs'] : [...DEFAULT_SAFE_TWEAK_IDS];
    return {
      gameId: $('web-preset-game').value || 'all',
      gpu3dPreset: $('web-preset-3d').value || 'low',
      vbsOff,
      selectedTweaks: tweaks,
      updatedAt: new Date().toISOString(),
    };
  }

  function hydrateFormFromPreset(preset) {
    if (!preset) return;
    if (preset.gameId) $('web-preset-game').value = preset.gameId;
    if (preset.gpu3dPreset) $('web-preset-3d').value = preset.gpu3dPreset;
    $('web-preset-vbs').checked = Boolean(
      preset.vbsOff || (Array.isArray(preset.selectedTweaks) && preset.selectedTweaks.includes('baremetal_vbs'))
    );
    const count = Array.isArray(preset.selectedTweaks) ? preset.selectedTweaks.length : DEFAULT_SAFE_TWEAK_IDS.length;
    $('web-preset-saved-meta').textContent = `Saved (${count} tweaks)`;
  }

  function renderView() {
    if (!window.BareFrameAuth) return;
    const isCloud = window.BareFrameAuth.isSupabaseConfigured();
    $('web-auth-engine-pill').textContent = isCloud ? 'Supabase Cloud TLS' : 'AES-256-GCM Vault';

    const summary = window.BareFrameAuth.getSessionSummary();
    $('web-auth-guest').classList.toggle('hidden', summary.signedIn);
    $('web-auth-dashboard').classList.toggle('hidden', !summary.signedIn);

    if (summary.signedIn && summary.user) {
      const name = summary.user.displayName || summary.user.email || 'Player';
      $('web-avatar').textContent = name.slice(0, 2).toUpperCase();
      $('web-account-name').textContent = name;
      $('web-account-email').textContent = summary.user.email;
      $('web-account-mode').textContent = summary.mode === 'supabase' ? 'Cloud synced' : 'Encrypted vault';
      if (summary.preset) {
        hydrateFormFromPreset(summary.preset);
      } else {
        $('web-preset-saved-meta').textContent = 'Not saved yet';
      }
    }
  }

  async function init() {
    if (!window.BareFrameAuth) return;

    // Handle OAuth redirect fragment if returning from GitHub / Discord
    try {
      await window.BareFrameAuth.consumeOAuthRedirectIfPresent();
    } catch (err) {
      setAlert('web-auth-alert', err.message || 'OAuth sign-in failed.');
    }

    $('web-tab-signin').addEventListener('click', () => setMode('signin'));
    $('web-tab-signup').addEventListener('click', () => setMode('signup'));
    $('web-auth-password').addEventListener('input', updateStrengthMeter);

    $('web-toggle-pw').addEventListener('click', () => {
      const inp = $('web-auth-password');
      const show = inp.type === 'password';
      inp.type = show ? 'text' : 'password';
      $('web-toggle-pw').textContent = show ? 'Hide' : 'Show';
    });

    $('web-auth-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const btn = $('web-auth-submit');
      btn.disabled = true;
      setAlert('web-auth-alert', '');
      try {
        const email = $('web-auth-email').value;
        const password = $('web-auth-password').value;
        if (mode === 'signup') {
          const res = await window.BareFrameAuth.signUp({
            email,
            password,
            displayName: $('web-auth-name').value,
            preset: buildPresetFromForm(),
          });
          $('web-auth-password').value = '';
          if (res.confirmationRequired) {
            setAlert('web-auth-alert', res.message, true);
            setMode('signin');
          } else {
            renderView();
          }
        } else {
          await window.BareFrameAuth.signIn({ email, password });
          $('web-auth-password').value = '';
          renderView();
        }
      } catch (err) {
        setAlert('web-auth-alert', err.message || 'Authentication failed.');
      } finally {
        btn.disabled = false;
      }
    });

    $('web-oauth-github').addEventListener('click', async () => {
      try {
        await window.BareFrameAuth.signInWithOAuth('github', window.location.href.split('#')[0]);
      } catch (err) {
        setAlert('web-auth-alert', err.message);
      }
    });

    $('web-oauth-discord').addEventListener('click', async () => {
      try {
        await window.BareFrameAuth.signInWithOAuth('discord', window.location.href.split('#')[0]);
      } catch (err) {
        setAlert('web-auth-alert', err.message);
      }
    });

    $('web-signout-btn').addEventListener('click', async () => {
      await window.BareFrameAuth.signOut();
      renderView();
    });

    $('web-save-preset-btn').addEventListener('click', async () => {
      const btn = $('web-save-preset-btn');
      btn.disabled = true;
      try {
        const saved = await window.BareFrameAuth.savePreset(buildPresetFromForm());
        hydrateFormFromPreset(saved);
        setAlert('web-sync-alert', 'Preset encrypted and saved to your account.', true);
      } catch (err) {
        setAlert('web-sync-alert', err.message || 'Could not save preset.');
      } finally {
        btn.disabled = false;
      }
    });

    $('web-export-sync-btn').addEventListener('click', async () => {
      setAlert('web-sync-alert', '');
      try {
        const code = await window.BareFrameAuth.exportSyncCode(
          buildPresetFromForm(),
          $('web-sync-pass').value
        );
        $('web-sync-code').value = code;
        if (navigator.clipboard && navigator.clipboard.writeText) {
          await navigator.clipboard.writeText(code).catch(() => {});
        }
        setAlert(
          'web-sync-alert',
          'Encrypted BF1 sync code generated and copied. Paste it into BareFrame Desktop → Account.',
          true
        );
      } catch (err) {
        setAlert('web-sync-alert', err.message);
      }
    });

    $('web-import-sync-btn').addEventListener('click', async () => {
      setAlert('web-sync-alert', '');
      try {
        const preset = await window.BareFrameAuth.importSyncCode(
          $('web-sync-code').value,
          $('web-sync-pass').value
        );
        hydrateFormFromPreset(preset);
        setAlert('web-sync-alert', `Decrypted & loaded preset (${preset.selectedTweaks.length} tweaks).`, true);
      } catch (err) {
        setAlert('web-sync-alert', err.message);
      }
    });

    renderView();
  }

  init();
})();
