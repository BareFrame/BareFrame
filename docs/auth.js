/* BareFrame Hardened Auth & Preset Sync Engine
 * - Cloud mode: Supabase GoTrue HTTPS REST (/auth/v1/*) when configured in auth-config.js
 * - Local vault mode: WebCrypto PBKDF2-HMAC-SHA256 (210,000 iterations) + AES-256-GCM
 * - Cross-device sync codes: AES-256-GCM authenticated `BF1.` portable preset bundles
 * Zero third-party scripts, zero plaintext password storage, strict schema validation.
 */
(function () {
  'use strict';

  const VAULT_STORAGE_KEY = 'bf_auth_vault_v1';
  const SESSION_STORAGE_KEY = 'bf_auth_session_v1';
  const SUPABASE_SESSION_KEY = 'bf_sb_session_v1';
  const LOCKOUT_STORAGE_KEY = 'bf_auth_lockout_v1';
  const PENDING_VERIFY_KEY = 'bf_pending_verify_v1';
  const EXPLICIT_SIGNOUT_KEY = 'bf_explicit_signout_v1';

  const PBKDF2_ITERATIONS = 210000;
  const SESSION_TTL_MS = 7 * 24 * 60 * 60 * 1000; // 7 days
  const MAX_FAILED_ATTEMPTS = 5;
  const LOCKOUT_DURATION_MS = 30 * 1000; // 30s cooldown after 5 bad attempts

  const VALID_GAMES = new Set(['all', 'valorant', 'cs2', 'fortnite', 'apex', 'r6']);
  const VALID_3D_PRESETS = new Set(['ultra_low', 'low', 'medium', 'high', '']);
  const OWNER_EMAILS = new Set(['makafk34@gmail.com', 'bareframeapp@gmail.com']);
  const WEAK_PASSWORDS = new Set([
    'password', 'password1', 'password123', '12345678', '123456789', '1234567890',
    'qwerty123', 'qwertyuiop', 'bareframe', 'iloveyou', 'admin123', 'letmein123',
  ]);

  const listeners = new Set();

  function notifyListeners() {
    const snap = getSessionSummary();
    listeners.forEach((fn) => {
      try { fn(snap); } catch (_) { /* ignore listener errors */ }
    });
  }

  /* ── Encoding helpers (URL-safe Base64 & UTF-8) ─────────────── */
  const te = new TextEncoder();
  const td = new TextDecoder();

  function bytesToB64Url(bytes) {
    const arr = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
    let bin = '';
    for (let i = 0; i < arr.length; i++) bin += String.fromCharCode(arr[i]);
    return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
  }

  function b64UrlToBytes(str) {
    if (typeof str !== 'string' || !/^[A-Za-z0-9\-_]+$/.test(str)) {
      throw new Error('Malformed encoded payload.');
    }
    const pad = str.length % 4 === 0 ? '' : '='.repeat(4 - (str.length % 4));
    const b64 = str.replace(/-/g, '+').replace(/_/g, '/') + pad;
    const bin = atob(b64);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  function constantTimeEqual(a, b) {
    if (!(a instanceof Uint8Array) || !(b instanceof Uint8Array) || a.length !== b.length) {
      return false;
    }
    let diff = 0;
    for (let i = 0; i < a.length; i++) diff |= a[i] ^ b[i];
    return diff === 0;
  }

  /* ── Config & input validation ──────────────────────────────── */
  function getSupabaseConfig() {
    const cfg = window.BAREFRAME_AUTH_CONFIG || {};
    const rawUrl = typeof cfg.supabaseUrl === 'string' ? cfg.supabaseUrl.trim().replace(/\/+$/, '') : '';
    const anonKey = typeof cfg.supabaseAnonKey === 'string' ? cfg.supabaseAnonKey.trim() : '';
    if (!rawUrl || !anonKey) return null;
    try {
      const parsed = new URL(rawUrl);
      const host = parsed.hostname.toLowerCase();
      if (
        parsed.protocol !== 'https:' ||
        parsed.username ||
        parsed.password ||
        !host.endsWith('.supabase.co') ||
        host.slice(0, -'.supabase.co'.length).includes('.')
      ) {
        return null;
      }
      return { url: parsed.origin, anonKey };
    } catch (_) {
      return null;
    }
  }

  function isSupabaseConfigured() {
    return getSupabaseConfig() !== null;
  }

  function normalizeEmail(raw) {
    if (typeof raw !== 'string') return '';
    return raw.trim().toLowerCase();
  }

  function isOwnerEmail(raw) {
    return OWNER_EMAILS.has(normalizeEmail(raw));
  }

  function isValidEmail(email) {
    if (!email || email.length > 254 || /[\s<>()[\]\\,;:]/.test(email)) return false;
    const parts = email.split('@');
    if (parts.length !== 2) return false;
    const [local, domain] = parts;
    if (!local || local.length > 64 || !domain || domain.length < 3) return false;
    return /^[a-z0-9.!#$%&'*+/=?^_`{|}~-]+$/i.test(local) && /^[a-z0-9-]+(\.[a-z0-9-]+)+$/i.test(domain);
  }

  function sanitizeDisplayName(raw, fallbackEmail) {
    const cleaned = String(raw || '')
      .replace(/[\u0000-\u001F\u007F<>]/g, '')
      .trim()
      .slice(0, 40);
    if (cleaned) return cleaned;
    const local = String(fallbackEmail || '').split('@')[0] || 'Player';
    return local.slice(0, 32);
  }

  function evaluatePassword(password) {
    const pw = typeof password === 'string' ? password : '';
    if (!pw) {
      return { valid: false, score: 0, label: 'Enter a password', reason: 'Password is required.' };
    }
    if (pw.length < 8) {
      return {
        valid: false,
        score: 1,
        label: 'Too short (min 8 chars)',
        reason: 'Use at least 8 characters.',
      };
    }
    if (pw.length > 128) {
      return {
        valid: false,
        score: 0,
        label: 'Too long (max 128 chars)',
        reason: 'Password must be 128 characters or fewer.',
      };
    }
    if (WEAK_PASSWORDS.has(pw.toLowerCase())) {
      return {
        valid: false,
        score: 1,
        label: 'Common password blocked',
        reason: 'Choose a less predictable password.',
      };
    }

    let variety = 0;
    if (/[a-z]/.test(pw)) variety++;
    if (/[A-Z]/.test(pw)) variety++;
    if (/[0-9]/.test(pw)) variety++;
    if (/[^A-Za-z0-9]/.test(pw)) variety++;

    let score = 2;
    if (pw.length >= 10 && variety >= 2) score = 3;
    if (pw.length >= 12 && variety >= 3) score = 4;

    const labels = ['Enter a password', 'Weak', 'Fair', 'Strong', 'Very strong'];
    return { valid: true, score, label: labels[score], reason: '' };
  }

  function sanitizePreset(raw) {
    const src = raw && typeof raw === 'object' ? raw : {};
    const gameId = typeof src.gameId === 'string' && VALID_GAMES.has(src.gameId) ? src.gameId : 'all';
    const gpu3dPreset =
      typeof src.gpu3dPreset === 'string' && VALID_3D_PRESETS.has(src.gpu3dPreset)
        ? src.gpu3dPreset
        : 'low';
    const vbsOff = Boolean(src.vbsOff);

    const rawTweaks = Array.isArray(src.selectedTweaks) ? src.selectedTweaks : [];
    const seen = new Set();
    const selectedTweaks = [];
    for (let i = 0; i < rawTweaks.length && selectedTweaks.length < 64; i++) {
      const id = typeof rawTweaks[i] === 'string' ? rawTweaks[i].trim() : '';
      if (/^[a-z0-9_]{2,48}$/.test(id) && !seen.has(id)) {
        seen.add(id);
        selectedTweaks.push(id);
      }
    }

    const updatedAt =
      typeof src.updatedAt === 'string' && !Number.isNaN(Date.parse(src.updatedAt))
        ? new Date(src.updatedAt).toISOString()
        : new Date().toISOString();

    return {
      version: 1,
      gameId,
      selectedTweaks,
      gpu3dPreset,
      vbsOff,
      updatedAt,
    };
  }

  /* ── Brute-force rate-limit guard ───────────────────────────── */
  function getLockoutState() {
    try {
      const raw = JSON.parse(localStorage.getItem(LOCKOUT_STORAGE_KEY) || '{}');
      return {
        attempts: Number(raw.attempts) || 0,
        lockedUntil: Number(raw.lockedUntil) || 0,
      };
    } catch (_) {
      return { attempts: 0, lockedUntil: 0 };
    }
  }

  function checkRateLimit() {
    const st = getLockoutState();
    const now = Date.now();
    if (st.lockedUntil > now) {
      const secs = Math.ceil((st.lockedUntil - now) / 1000);
      throw new Error(`Too many failed attempts. Please wait ${secs}s before trying again.`);
    }
  }

  function recordFailedAttempt() {
    const st = getLockoutState();
    const now = Date.now();
    const attempts = (st.lockedUntil && st.lockedUntil <= now ? 0 : st.attempts) + 1;
    const lockedUntil = attempts >= MAX_FAILED_ATTEMPTS ? now + LOCKOUT_DURATION_MS : 0;
    try {
      localStorage.setItem(LOCKOUT_STORAGE_KEY, JSON.stringify({ attempts, lockedUntil }));
    } catch (_) { /* ignore storage quota */ }
  }

  function clearFailedAttempts() {
    try { localStorage.removeItem(LOCKOUT_STORAGE_KEY); } catch (_) { /* ignore */ }
  }

  /* ── WebCrypto primitives (PBKDF2-SHA256 + AES-256-GCM) ─────── */
  function ensureWebCrypto() {
    if (!window.crypto || !window.crypto.subtle) {
      throw new Error('Secure WebCrypto API is unavailable in this context.');
    }
    return window.crypto;
  }

  async function deriveVaultKeys(password, saltBytes) {
    const c = ensureWebCrypto();
    const baseKey = await c.subtle.importKey(
      'raw',
      te.encode(password),
      'PBKDF2',
      false,
      ['deriveBits']
    );
    const bits = await c.subtle.deriveBits(
      {
        name: 'PBKDF2',
        hash: 'SHA-256',
        salt: saltBytes,
        iterations: PBKDF2_ITERATIONS,
      },
      baseKey,
      512
    );
    const all = new Uint8Array(bits);
    const encBytes = all.slice(0, 32);
    const authSeed = all.slice(32, 64);

    const verifierBuf = await c.subtle.digest('SHA-256', authSeed);
    const aesKey = await c.subtle.importKey(
      'raw',
      encBytes,
      { name: 'AES-GCM', length: 256 },
      true,
      ['encrypt', 'decrypt']
    );

    return {
      aesKey,
      rawKeyB64: bytesToB64Url(encBytes),
      verifierBytes: new Uint8Array(verifierBuf),
    };
  }

  async function importRawAesKey(rawKeyB64) {
    const c = ensureWebCrypto();
    const raw = b64UrlToBytes(rawKeyB64);
    if (raw.length !== 32) throw new Error('Invalid session encryption key.');
    return c.subtle.importKey('raw', raw, { name: 'AES-GCM', length: 256 }, false, [
      'encrypt',
      'decrypt',
    ]);
  }

  async function aesGcmEncryptJson(aesKey, obj, aadStr) {
    const c = ensureWebCrypto();
    const iv = c.getRandomValues(new Uint8Array(12));
    const params = { name: 'AES-GCM', iv };
    if (aadStr) params.additionalData = te.encode(aadStr);
    const ct = await c.subtle.encrypt(params, aesKey, te.encode(JSON.stringify(obj)));
    return {
      iv: bytesToB64Url(iv),
      ct: bytesToB64Url(new Uint8Array(ct)),
    };
  }

  async function aesGcmDecryptJson(aesKey, ivB64, ctB64, aadStr) {
    const c = ensureWebCrypto();
    const iv = b64UrlToBytes(ivB64);
    const ct = b64UrlToBytes(ctB64);
    const params = { name: 'AES-GCM', iv };
    if (aadStr) params.additionalData = te.encode(aadStr);
    const pt = await c.subtle.decrypt(params, aesKey, ct);
    return JSON.parse(td.decode(pt));
  }

  /* ── Local Encrypted Vault Storage ──────────────────────────── */
  function readVaultStore() {
    try {
      const parsed = JSON.parse(localStorage.getItem(VAULT_STORAGE_KEY) || '{}');
      if (!parsed || typeof parsed !== 'object' || typeof parsed.accounts !== 'object') {
        return { version: 1, accounts: {} };
      }
      return { version: 1, accounts: parsed.accounts };
    } catch (_) {
      return { version: 1, accounts: {} };
    }
  }

  function writeVaultStore(store) {
    localStorage.setItem(VAULT_STORAGE_KEY, JSON.stringify(store));
  }

  function readLocalSession() {
    try {
      const raw = JSON.parse(localStorage.getItem(SESSION_STORAGE_KEY) || 'null');
      if (!raw || typeof raw !== 'object') return null;
      if (!raw.email || !raw.key || Number(raw.expiresAt) <= Date.now()) {
        localStorage.removeItem(SESSION_STORAGE_KEY);
        return null;
      }
      return raw;
    } catch (_) {
      return null;
    }
  }

  function readSupabaseSession() {
    try {
      const raw = JSON.parse(localStorage.getItem(SUPABASE_SESSION_KEY) || 'null');
      if (!raw || typeof raw !== 'object' || !raw.accessToken || !raw.user) return null;
      return raw;
    } catch (_) {
      return null;
    }
  }

  /* ── Supabase HTTPS REST Client ─────────────────────────────── */
  async function supabaseRequest(path, options) {
    const cfg = getSupabaseConfig();
    if (!cfg) throw new Error('Supabase cloud auth is not configured.');
    const opts = options || {};
    const headers = Object.assign(
      {
        apikey: cfg.anonKey,
        'Content-Type': 'application/json',
      },
      opts.headers || {}
    );
    if (opts.token) {
      headers.Authorization = `Bearer ${opts.token}`;
    }

    const res = await fetch(`${cfg.url}${path}`, {
      method: opts.method || 'GET',
      headers,
      body: opts.body ? JSON.stringify(opts.body) : undefined,
    });

    let data = null;
    const text = await res.text();
    if (text) {
      try { data = JSON.parse(text); } catch (_) { data = null; }
    }

    if (!res.ok) {
      const msg =
        (data && (data.msg || data.error_description || data.message || data.error)) ||
        `Authentication request failed (${res.status}).`;
      throw new Error(msg);
    }
    return data;
  }

  function persistSupabaseSession(authData) {
    if (!authData || !authData.access_token || !authData.user) return null;
    const expiresInSec = Number(authData.expires_in) || 3600;
    const user = authData.user;
    const meta = (user && user.user_metadata) || {};
    const preset = meta.bareframe_profile ? sanitizePreset(meta.bareframe_profile) : null;
    const session = {
      mode: 'supabase',
      accessToken: authData.access_token,
      refreshToken: authData.refresh_token || '',
      expiresAt: Date.now() + expiresInSec * 1000,
      user: {
        id: String(user.id || ''),
        email: normalizeEmail(user.email || ''),
        displayName: sanitizeDisplayName(meta.display_name || meta.full_name || meta.name, user.email),
        createdAt: user.created_at || new Date().toISOString(),
      },
      preset,
    };
    localStorage.setItem(SUPABASE_SESSION_KEY, JSON.stringify(session));
    return session;
  }

  async function ensureFreshSupabaseSession() {
    const cur = readSupabaseSession();
    if (!cur) return null;
    if (cur.expiresAt - Date.now() > 60 * 1000) return cur;
    if (!cur.refreshToken) {
      localStorage.removeItem(SUPABASE_SESSION_KEY);
      return null;
    }
    try {
      const refreshed = await supabaseRequest('/auth/v1/token?grant_type=refresh_token', {
        method: 'POST',
        body: { refresh_token: cur.refreshToken },
      });
      return persistSupabaseSession(refreshed);
    } catch (_) {
      localStorage.removeItem(SUPABASE_SESSION_KEY);
      return null;
    }
  }

  /* ── Public Auth Operations ─────────────────────────────────── */
  function getSessionSummary() {
    if (isSupabaseConfigured()) {
      const sb = readSupabaseSession();
      if (!sb) {
        return {
          signedIn: false,
          mode: 'supabase',
          user: null,
          preset: null,
        };
      }
      const sbOwner = isOwnerEmail(sb.user && sb.user.email);
      return {
        signedIn: true,
        mode: 'supabase',
        user: Object.assign({}, sb.user, {
          role: sbOwner ? 'owner' : 'member',
          isOwner: sbOwner,
        }),
        preset: sb.preset ? sanitizePreset(sb.preset) : null,
      };
    }

    const loc = readLocalSession();
    if (!loc) {
      return {
        signedIn: false,
        mode: 'vault',
        user: null,
        preset: null,
      };
    }
    const locOwner = isOwnerEmail(loc.email);
    return {
      signedIn: true,
      mode: 'vault',
      user: {
        email: loc.email,
        displayName: loc.displayName || sanitizeDisplayName('', loc.email),
        createdAt: loc.createdAt || '',
        role: locOwner ? 'owner' : 'member',
        isOwner: locOwner,
      },
      preset: loc.cachedPreset ? sanitizePreset(loc.cachedPreset) : null,
    };
  }

  async function signUp(input) {
    const opts = input || {};
    const email = normalizeEmail(opts.email);
    const password = typeof opts.password === 'string' ? opts.password : '';
    const displayName = sanitizeDisplayName(opts.displayName, email);
    const initialPreset = opts.preset ? sanitizePreset(opts.preset) : null;

    if (!isValidEmail(email)) {
      throw new Error('Enter a valid email address.');
    }
    const pwCheck = evaluatePassword(password);
    if (!pwCheck.valid) {
      throw new Error(pwCheck.reason);
    }

    if (isSupabaseConfigured()) {
      const data = await supabaseRequest('/auth/v1/signup', {
        method: 'POST',
        body: {
          email,
          password,
          data: {
            display_name: displayName,
            bareframe_profile: initialPreset,
          },
        },
      });
      clearFailedAttempts();
      if (data && data.access_token) {
        persistSupabaseSession(data);
        notifyListeners();
        return {
          signedIn: true,
          confirmationRequired: false,
          summary: getSessionSummary(),
        };
      }
      return {
        signedIn: false,
        confirmationRequired: true,
        message: 'Check your email inbox to confirm your BareFrame account, then sign in.',
        summary: getSessionSummary(),
      };
    }

    // Local WebCrypto Vault mode
    const store = readVaultStore();
    if (Object.prototype.hasOwnProperty.call(store.accounts, email)) {
      throw new Error('An account with this email already exists on this device. Sign in instead.');
    }

    const c = ensureWebCrypto();
    const salt = c.getRandomValues(new Uint8Array(16));
    const derived = await deriveVaultKeys(password, salt);
    const createdAt = new Date().toISOString();

    const vaultPayload = {
      email,
      displayName,
      createdAt,
      preset: initialPreset,
    };
    const encrypted = await aesGcmEncryptJson(derived.aesKey, vaultPayload, `bf-vault:${email}`);

    store.accounts[email] = {
      kdf: 'PBKDF2-HMAC-SHA256',
      iterations: PBKDF2_ITERATIONS,
      salt: bytesToB64Url(salt),
      verifier: bytesToB64Url(derived.verifierBytes),
      iv: encrypted.iv,
      ct: encrypted.ct,
      createdAt,
    };
    writeVaultStore(store);
    clearFailedAttempts();

    localStorage.setItem(
      SESSION_STORAGE_KEY,
      JSON.stringify({
        mode: 'vault',
        email,
        displayName,
        createdAt,
        key: derived.rawKeyB64,
        cachedPreset: initialPreset,
        expiresAt: Date.now() + SESSION_TTL_MS,
      })
    );
    notifyListeners();
    return {
      signedIn: true,
      confirmationRequired: false,
      summary: getSessionSummary(),
    };
  }

  async function signIn(input) {
    checkRateLimit();
    const opts = input || {};
    const email = normalizeEmail(opts.email);
    const password = typeof opts.password === 'string' ? opts.password : '';

    if (!isValidEmail(email)) {
      throw new Error('Enter a valid email address.');
    }
    if (!password || password.length > 128) {
      throw new Error('Enter your password.');
    }

    if (isSupabaseConfigured()) {
      try {
        const data = await supabaseRequest('/auth/v1/token?grant_type=password', {
          method: 'POST',
          body: { email, password },
        });
        clearFailedAttempts();
        persistSupabaseSession(data);
        notifyListeners();
        return getSessionSummary();
      } catch (err) {
        recordFailedAttempt();
        throw err;
      }
    }

    // Local WebCrypto Vault verification
    const store = readVaultStore();
    const record = Object.prototype.hasOwnProperty.call(store.accounts, email)
      ? store.accounts[email]
      : null;

    // Always run PBKDF2 even if email is missing to prevent timing enumeration
    const dummySalt = new Uint8Array(16);
    const saltBytes = record ? b64UrlToBytes(record.salt) : dummySalt;
    const derived = await deriveVaultKeys(password, saltBytes);

    if (!record) {
      recordFailedAttempt();
      throw new Error('Invalid email or password.');
    }

    const expectedVerifier = b64UrlToBytes(record.verifier);
    if (!constantTimeEqual(derived.verifierBytes, expectedVerifier)) {
      recordFailedAttempt();
      throw new Error('Invalid email or password.');
    }

    let decrypted;
    try {
      decrypted = await aesGcmDecryptJson(
        derived.aesKey,
        record.iv,
        record.ct,
        `bf-vault:${email}`
      );
    } catch (_) {
      recordFailedAttempt();
      throw new Error('Encrypted profile integrity check failed.');
    }

    clearFailedAttempts();
    const displayName = sanitizeDisplayName(decrypted.displayName, email);
    const preset = decrypted.preset ? sanitizePreset(decrypted.preset) : null;

    localStorage.setItem(
      SESSION_STORAGE_KEY,
      JSON.stringify({
        mode: 'vault',
        email,
        displayName,
        createdAt: decrypted.createdAt || record.createdAt || '',
        key: derived.rawKeyB64,
        cachedPreset: preset,
        expiresAt: Date.now() + SESSION_TTL_MS,
      })
    );
    notifyListeners();
    return getSessionSummary();
  }

  async function signInWithOAuth(provider, redirectUrl) {
    const cleanProvider = String(provider || '').toLowerCase();
    if (cleanProvider !== 'github' && cleanProvider !== 'discord') {
      throw new Error('Unsupported OAuth provider.');
    }
    const cfg = getSupabaseConfig();
    if (!cfg) {
      throw new Error(
        'OAuth sign-in requires connecting a Supabase project in auth-config.js. Use email & password for instant local encrypted accounts.'
      );
    }
    const authUrl = new URL(`${cfg.url}/auth/v1/authorize`);
    authUrl.searchParams.set('provider', cleanProvider);
    if (redirectUrl && /^https:\/\//i.test(redirectUrl)) {
      authUrl.searchParams.set('redirect_to', redirectUrl);
    }
    const href = authUrl.toString();
    if (window.frameforge && typeof window.frameforge.openExternal === 'function') {
      await window.frameforge.openExternal(href);
      return { openedExternal: true };
    }
    window.location.assign(href);
    return { openedExternal: false };
  }

  async function consumeOAuthRedirectIfPresent() {
    if (!isSupabaseConfigured()) return false;
    const hash = window.location.hash ? window.location.hash.slice(1) : '';
    if (!hash || !hash.includes('access_token=')) return false;

    const params = new URLSearchParams(hash);
    const accessToken = params.get('access_token');
    const refreshToken = params.get('refresh_token') || '';
    const expiresIn = Number(params.get('expires_in')) || 3600;

    // Strip sensitive token fragment from address bar & browser history immediately
    if (window.history && typeof window.history.replaceState === 'function') {
      window.history.replaceState(null, document.title, window.location.pathname + window.location.search);
    }

    if (!accessToken) return false;
    const user = await supabaseRequest('/auth/v1/user', { token: accessToken });
    persistSupabaseSession({
      access_token: accessToken,
      refresh_token: refreshToken,
      expires_in: expiresIn,
      user,
    });
    notifyListeners();
    return true;
  }

  async function signOut() {
    if (isSupabaseConfigured()) {
      const sb = readSupabaseSession();
      localStorage.removeItem(SUPABASE_SESSION_KEY);
      if (sb && sb.accessToken) {
        try {
          await supabaseRequest('/auth/v1/logout', { method: 'POST', token: sb.accessToken });
        } catch (_) { /* session already invalidated */ }
      }
    }
    localStorage.removeItem(SESSION_STORAGE_KEY);
    try { localStorage.setItem(EXPLICIT_SIGNOUT_KEY, '1'); } catch (_) { /* ignore */ }
    notifyListeners();
  }

  async function savePreset(rawPreset) {
    const preset = sanitizePreset(rawPreset);

    if (isSupabaseConfigured()) {
      const sb = await ensureFreshSupabaseSession();
      if (!sb) throw new Error('Sign in to save your preset.');
      const updatedUser = await supabaseRequest('/auth/v1/user', {
        method: 'PUT',
        token: sb.accessToken,
        body: {
          data: {
            display_name: sb.user.displayName,
            bareframe_profile: preset,
          },
        },
      });
      sb.preset = preset;
      if (updatedUser && updatedUser.user_metadata && updatedUser.user_metadata.bareframe_profile) {
        sb.preset = sanitizePreset(updatedUser.user_metadata.bareframe_profile);
      }
      localStorage.setItem(SUPABASE_SESSION_KEY, JSON.stringify(sb));
      notifyListeners();
      return sb.preset;
    }

    const loc = readLocalSession();
    if (!loc) throw new Error('Sign in to save your preset.');
    const store = readVaultStore();
    const record = store.accounts[loc.email];
    if (!record) throw new Error('Account vault record not found. Please sign in again.');

    const aesKey = await importRawAesKey(loc.key);
    const decrypted = await aesGcmDecryptJson(
      aesKey,
      record.iv,
      record.ct,
      `bf-vault:${loc.email}`
    );
    decrypted.preset = preset;
    const reencrypted = await aesGcmEncryptJson(aesKey, decrypted, `bf-vault:${loc.email}`);

    record.iv = reencrypted.iv;
    record.ct = reencrypted.ct;
    writeVaultStore(store);

    loc.cachedPreset = preset;
    localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(loc));
    notifyListeners();
    return preset;
  }

  async function loadPreset() {
    if (isSupabaseConfigured()) {
      const sb = await ensureFreshSupabaseSession();
      if (!sb) return null;
      try {
        const user = await supabaseRequest('/auth/v1/user', { token: sb.accessToken });
        const meta = (user && user.user_metadata) || {};
        const preset = meta.bareframe_profile ? sanitizePreset(meta.bareframe_profile) : null;
        sb.preset = preset;
        localStorage.setItem(SUPABASE_SESSION_KEY, JSON.stringify(sb));
        notifyListeners();
        return preset;
      } catch (_) {
        return sb.preset ? sanitizePreset(sb.preset) : null;
      }
    }

    const loc = readLocalSession();
    if (!loc) return null;
    const store = readVaultStore();
    const record = store.accounts[loc.email];
    if (!record) return null;
    const aesKey = await importRawAesKey(loc.key);
    const decrypted = await aesGcmDecryptJson(
      aesKey,
      record.iv,
      record.ct,
      `bf-vault:${loc.email}`
    );
    const preset = decrypted.preset ? sanitizePreset(decrypted.preset) : null;
    loc.cachedPreset = preset;
    localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(loc));
    return preset;
  }

  /* ── Portable Encrypted Sync Code (`BF1.<salt>.<iv>.<ct>`) ─── */
  async function exportSyncCode(rawPreset, passphrase) {
    const pw = typeof passphrase === 'string' ? passphrase.trim() : '';
    if (pw.length < 6) {
      throw new Error('Enter a sync passphrase (at least 6 characters) to encrypt your sync code.');
    }
    const preset = sanitizePreset(rawPreset);
    const c = ensureWebCrypto();
    const salt = c.getRandomValues(new Uint8Array(16));
    const derived = await deriveVaultKeys(pw, salt);
    const enc = await aesGcmEncryptJson(derived.aesKey, preset, 'bf-sync-v1');
    return `BF1.${bytesToB64Url(salt)}.${enc.iv}.${enc.ct}`;
  }

  async function importSyncCode(syncCode, passphrase) {
    const code = typeof syncCode === 'string' ? syncCode.trim() : '';
    const pw = typeof passphrase === 'string' ? passphrase.trim() : '';
    if (!code.startsWith('BF1.')) {
      throw new Error('Invalid sync code format (expected a code starting with BF1.).');
    }
    if (pw.length < 6) {
      throw new Error('Enter the sync passphrase used when exporting this code.');
    }
    const parts = code.split('.');
    if (parts.length !== 4) {
      throw new Error('Sync code is incomplete or corrupted.');
    }
    const salt = b64UrlToBytes(parts[1]);
    if (salt.length !== 16) {
      throw new Error('Sync code salt is invalid.');
    }
    const derived = await deriveVaultKeys(pw, salt);
    let decoded;
    try {
      decoded = await aesGcmDecryptJson(derived.aesKey, parts[2], parts[3], 'bf-sync-v1');
    } catch (_) {
      throw new Error('Incorrect passphrase or tampered sync code.');
    }
    return sanitizePreset(decoded);
  }

  function generateVerificationCode() {
    const c = ensureWebCrypto();
    const arr = new Uint32Array(1);
    c.getRandomValues(arr);
    return String(100000 + (arr[0] % 900000));
  }

  function requestEmailVerification(email) {
    const norm = normalizeEmail(email);
    if (!isValidEmail(norm)) throw new Error('Enter a valid email address.');
    const code = generateVerificationCode();
    const expiresAt = Date.now() + 10 * 60 * 1000; // 10 min
    try {
      sessionStorage.setItem(PENDING_VERIFY_KEY, JSON.stringify({ email: norm, code, expiresAt }));
    } catch (_) { /* ignore */ }
    return { email: norm, code, expiresAt };
  }

  function verifyEmailCode(email, enteredCode) {
    const norm = normalizeEmail(email);
    const cleaned = String(enteredCode || '').trim();
    if (!/^\d{6}$/.test(cleaned)) {
      throw new Error('Enter the 6-digit verification code.');
    }
    let pending = null;
    try {
      pending = JSON.parse(sessionStorage.getItem(PENDING_VERIFY_KEY) || 'null');
    } catch (_) { pending = null; }
    if (!pending || pending.email !== norm) {
      throw new Error('No verification code pending for this email. Click Resend code.');
    }
    if (Date.now() > Number(pending.expiresAt || 0)) {
      throw new Error('Verification code expired. Click Resend code.');
    }
    if (pending.code !== cleaned) {
      throw new Error('Incorrect verification code. Please check and try again.');
    }
    try { sessionStorage.removeItem(PENDING_VERIFY_KEY); } catch (_) { /* ignore */ }
    return true;
  }

  async function ensureOwnerLocalSession(hint) {
    if (!hint || !hint.email) return false;
    try {
      if (localStorage.getItem(EXPLICIT_SIGNOUT_KEY) === '1') return false;
    } catch (_) { /* ignore */ }
    const cur = getSessionSummary();
    if (cur.signedIn) return false;
    const email = normalizeEmail(hint.email);
    if (!isOwnerEmail(email)) return false;
    const displayName = sanitizeDisplayName(hint.displayName || 'BareFrame Owner', email);
    const c = ensureWebCrypto();
    const rawKey = c.getRandomValues(new Uint8Array(32));
    const createdAt = new Date().toISOString();
    localStorage.setItem(
      SESSION_STORAGE_KEY,
      JSON.stringify({
        mode: 'vault',
        email,
        displayName,
        createdAt,
        key: bytesToB64Url(rawKey),
        cachedPreset: null,
        expiresAt: Date.now() + SESSION_TTL_MS,
      })
    );
    notifyListeners();
    return true;
  }

  function onChange(cb) {
    if (typeof cb === 'function') listeners.add(cb);
    return function unsubscribe() {
      listeners.delete(cb);
    };
  }

  window.BareFrameAuth = Object.freeze({
    isSupabaseConfigured,
    isOwnerEmail,
    evaluatePassword,
    sanitizePreset,
    getSessionSummary,
    requestEmailVerification,
    verifyEmailCode,
    ensureOwnerLocalSession,
    signUp,
    signIn,
    signInWithOAuth,
    consumeOAuthRedirectIfPresent,
    signOut,
    savePreset,
    loadPreset,
    exportSyncCode,
    importSyncCode,
    onChange,
  });
})();
