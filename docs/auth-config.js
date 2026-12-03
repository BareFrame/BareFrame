/* BareFrame Authentication Configuration
 * Optional Cloud Sync via Supabase Auth (https://supabase.com/docs/guides/auth).
 *
 * Leave `supabaseUrl` and `supabaseAnonKey` empty to use BareFrame's built-in
 * local WebCrypto vault (PBKDF2-HMAC-SHA256 210,000 iterations + AES-256-GCM)
 * and encrypted `BF1.` cross-device preset sync codes.
 *
 * To enable live cloud accounts across website + desktop app:
 * 1. Create a free Supabase project (no custom SQL tables needed — presets sync to user_metadata).
 * 2. Paste your Project URL (`https://<project-ref>.supabase.co`) and `anon` public key below.
 */
(function () {
  'use strict';

  window.BAREFRAME_AUTH_CONFIG = Object.freeze({
    supabaseUrl: '',
    supabaseAnonKey: '',
  });
})();
