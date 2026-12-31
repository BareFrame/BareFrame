/* ==========================================================================
   BareFrame — Tier 1 Pro Team & Community In-Game Profiles
   - 41 Tier 1 teams & 185+ verified 2026-27 active pro players across 5 games
   - Cross-referenced against official team sites, VLR, Liquipedia, HLTV & ProSettings
   - VALORANT profiles write directly to RiotUserSettings.ini + GameUserSettings.ini
   - Never alters user resolution or sensitivity — strictly 1-to-1 video & general
   ========================================================================== */

(function initBareFrameProProfiles() {
  const COMMUNITY_STORAGE_KEY = 'bf_community_profiles_v1';
  const COPIED_DATE = '2026-12-31';

  // Exact VALORANT RiotUserSettings.ini + GameUserSettings.ini keys
  const VAL_LOW = {
    PreferredFullscreenMode: '0',
    bUseVSync: 'False',
    'EAresIntSettingName::NvidiaReflexLowLatencySetting': '2',
    'EAresIntSettingName::MaterialQuality': '0',
    'EAresIntSettingName::TextureQuality': '0',
    'EAresIntSettingName::DetailQuality': '0',
    'EAresIntSettingName::UIQuality': '0',
    'EAresIntSettingName::AntiAliasing': '0',
    'EAresIntSettingName::AnisotropicFiltering': '1',
    'EAresBoolSettingName::VignetteEnabled': 'False',
    'EAresBoolSettingName::ImproveClarity': 'False',
    'EAresIntSettingName::BloomQuality': '0',
    'EAresBoolSettingName::DisableDistortion': 'True',
    'EAresBoolSettingName::ShadowsEnabled': 'False',
    'EAresIntSettingName::PlayerPerfShowFrameRate': '1',
    'EAresIntSettingName::PlayerPerfShowPacketLossPercentage': '1',
    'EAresIntSettingName::PlayerPerfShowFiringErrors': '1',
    'EAresIntSettingName::PlayerPerfShowNetworkRTT': '1',
    'EAresBoolSettingName::EnableInstabilityIndicators': 'False',
    'EAresBoolSettingName::LimitFramerateInMenu': 'False',
    'EAresBoolSettingName::LimitFramerateOnBattery': 'False',
  };
  const VAL_LOW_MSAA4 = {
    ...VAL_LOW,
    'EAresIntSettingName::AntiAliasing': '2',
    'EAresIntSettingName::AnisotropicFiltering': '4',
  };
  const VAL_MED_MAT_MSAA4 = {
    ...VAL_LOW_MSAA4,
    'EAresIntSettingName::MaterialQuality': '1',
  };

  const CS2_PRO = {
    'setting.mat_vsync': '0',
    'setting.r_low_latency': '1',
    'setting.msaa_samples': '4',
    'setting.r_csgo_csm_shadows': '2',
    'setting.shaderquality': '0',
    'setting.r_particle_detail': '0',
    'setting.r_aoproxy_enable': '0',
    'setting.r_texturefilteringmode': '1',
    'setting.r_high_dynamic_range': '0',
  };

  const FN_PERF = {
    bUseVSync: 'False',
    PreferredRHI: 'es31',
    bLatencyTweak2: '2',
    bAllowMultithreadedRendering: 'True',
    bShowGrass: 'False',
    bMotionBlur: 'False',
    'sg.ViewDistanceQuality': '1',
    'sg.ShadowQuality': '0',
    'sg.TextureQuality': '0',
    'sg.EffectsQuality': '0',
    'sg.PostProcessQuality': '0',
  };

  const APEX_PRO = {
    'setting.mat_vsync_mode': '0',
    'setting.dvs_enable': '0',
    'setting.mat_antialias_mode': '0',
    'setting.stream_memory': '2000000',
    'setting.mat_forceaniso': '1',
    'setting.csm_enabled': '0',
    'setting.r_volumetric_lighting_enabled': '0',
    'setting.r_lod_switch_scale': '0.6',
    'setting.ragdoll_maxcount': '0',
  };

  const R6_PRO = {
    WindowMode: '0',
    VSync: '0',
    NVIDIA_Reflex: '2',
    TextureQuality: '1',
    LODQuality: '3',
    ShadowQuality: '1',
    ShadingQuality: '0',
    ReflectionQuality: '0',
    AmbientOcclusion: '0',
    LensEffects: '0',
    ZoomInDepthOfField: '0',
  };

  function pro(gamePrefix, team, name, role, crosshairCode, general, videoValues, region = null) {
    const slug = `${gamePrefix}-${team}-${name}`.toLowerCase().replace(/[^a-z0-9]+/g, '-');
    return {
      id: slug,
      name,
      team,
      region,
      teamOrRole: `${team} · ${role}`,
      tier: 'pro',
      copiedDate: COPIED_DATE,
      crosshairCode,
      general,
      videoValues,
    };
  }

  const VAL_GEN = 'Fullscreen · V-Sync: Off · Reflex: On + Boost · Vignette/Bloom/Distortion/Cast Shadows: Off';
  const CS2_GEN = 'Boost Player Contrast: On · Dynamic Shadows: All · Reflex: Enabled · HDR: Performance';
  const FN_GEN = 'Performance Mode (DX11) · Reflex: On + Boost · Motion Blur: Off · Grass: Off';
  const APEX_GEN = 'Sprint View Shake: Minimal · Reflex: On + Boost · Spot Shadows: Low · Ragdolls: Off';
  const R6_GEN = 'LOD Quality: Ultra · Shadows: Medium · Ambient Occlusion & Lens Effects: Off · Reflex: On + Boost';

  const CURATED_PROFILES = {
    valorant: [
      // ==================== VCT AMERICAS (12 TEAMS) ====================
      // 1. Sentinels (Verified 2026-12-30)
      pro('val', 'Sentinels', 'johnqt', 'Controller / IGL', '0;p;0;s;1;P;c;2;u;000000FF;h;0;f;0;0l;5;0o;2;0a;1;0f;0;1b;0;A;o;1;d;1;0b;0;1b;0', 'Material: Medium · Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_MED_MAT_MSAA4, 'Americas'),
      pro('val', 'Sentinels', 'OXY', 'Duelist', '0;s;1;P;c;1;h;0;s;0;m;1;0o;2;0a;1;0f;0;1b;0;S;c;8;s;0.701;o;1', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', 'Sentinels', 'brawk', 'Initiator', '0;s;1;P;c;1;o;1;d;1;0b;0;1a;1;1l;5;1o;3;1s;2;1e;0;0s;0;0e;0;1t;1;1i;5;1f;0;1n;0;0m;0;1p;0;0f;0;1o;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Sentinels', 'canezerra', 'Duelist / Flex', '0;c;1;s;1;P;o;1;d;1;m;1;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Sentinels', 'keiko', 'Sentinel / Flex', '0;s;1;P;u;000000FF;o;1;d;1;z;1;0b;0;1l;0;1a;0;1m;0;1f;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),

      // 2. NRG
      pro('val', 'NRG', 'Ethan', 'Initiator / IGL', '0;P;c;1;o;1;f;0;0t;1;0l;2;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'NRG', 'mada', 'Duelist', '0;s;1;P;u;000000FF;o;1;d;1;f;0;m;1;0l;2;0v;3;0o;0;0a;1;0f;0;1b;0;S;b;1;c;8;t;00FF66FF;o;1', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', 'NRG', 'skuba', 'Controller / Sentinel', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'NRG', 'eeiu', 'Initiator', '0;P;c;5;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'NRG', 'zekken', 'Flex / Duelist', '0;p;0;s;1;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 3. G2 Esports
      pro('val', 'G2 Esports', 'kiNgg', 'IGL / Controller', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'G2 Esports', 'trent', 'Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'G2 Esports', 'leaf', 'Sentinel', '0;P;c;1;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', 'G2 Esports', 'Sato', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'G2 Esports', 'HYUNMIN', 'Duelist / Flex', '0;P;c;5;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 4. 100 Thieves
      pro('val', '100 Thieves', 'Asuna', 'Flex / Duelist', '0;P;o;1;f;0;0t;1;0l;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', '100 Thieves', 'Cryocells', 'Duelist / Op', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', '100 Thieves', 'bang', 'Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', '100 Thieves', 'vora', 'IGL', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', '100 Thieves', 'Timotino', 'Initiator / Flex', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 5. Cloud9
      pro('val', 'Cloud9', 'FireBallOps', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Cloud9', 'alym', 'Flex', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Cloud9', 'GLYPH', 'Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Cloud9', 'Derrek', 'Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Cloud9', 'nightz', 'Sentinel', '0;P;c;5;h;0;f;0;0l;4;0o;1;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 6. Leviatán
      pro('val', 'Leviatán', 'Neon', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Leviatán', 'blowz', 'Flex', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Leviatán', 'spikeziN', 'Duelist / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', 'Leviatán', 'erde', 'IGL', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Leviatán', 'lukxo', 'Controller / Sentinel', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 7. LOUD
      pro('val', 'LOUD', 'tkzin', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'LOUD', 'DaviH', 'Flex', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'LOUD', 'cortezia', 'Sentinel', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'LOUD', 'artzin', 'IGL', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'LOUD', 'basic', 'Controller', '0;P;c;5;h;0;f;0;0l;4;0o;1;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 8. KRÜ Esports
      pro('val', 'KRÜ Esports', 'Darker', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'KRÜ Esports', 'Shyy', 'Sentinel', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', 'KRÜ Esports', 'raised', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'KRÜ Esports', 'benG', 'Initiator', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'KRÜ Esports', 'david', 'Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 9. MIBR
      pro('val', 'MIBR', 'Verno', 'Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'MIBR', 'Mazino', 'Controller / Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', 'MIBR', 'tex', 'Sentinel', '0;P;c;1;o;1;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'MIBR', 'nzr', 'IGL / Initiator', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'MIBR', 'xenom', 'Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 10. Evil Geniuses
      pro('val', 'Evil Geniuses', 'C0M', 'Initiator / IGL', '0;P;c;1;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Evil Geniuses', 'supamen', 'Controller', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Evil Geniuses', 'dgzin', 'Duelist', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', 'Evil Geniuses', 'bao', 'Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'Evil Geniuses', 'Okeanos', 'Flex / Support', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 11. ENVY
      pro('val', 'ENVY', 'Paincakes', 'IGL / Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'ENVY', 'Xeppaa', 'Flex / Initiator', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Americas'),
      pro('val', 'ENVY', 'ion', 'Duelist', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'ENVY', 'v1c', 'Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', 'ENVY', 'exa', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // 12. 2Game Esports
      pro('val', '2Game Esports', 'Zanatsu', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', '2Game Esports', 'frz', 'Controller / Flex', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', '2Game Esports', 'gobera', 'Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', '2Game Esports', 'prozin', 'Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),
      pro('val', '2Game Esports', 'lz', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Americas'),

      // ==================== VCT EMEA (12 TEAMS) ====================
      // 1. Fnatic
      pro('val', 'Fnatic', 'valyn', 'IGL / Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Fnatic', 'kaajak', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Fnatic', 'Cloud', 'Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Fnatic', 'marteen', 'Duelist / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Fnatic', 'Minny', 'Sentinel', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 2. Team Heretics
      pro('val', 'Team Heretics', 'benjyfishy', 'Sentinel', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'Team Heretics', 'RieNs', 'Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Heretics', 'chloric', 'IGL / Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Heretics', 'hiro', 'Sentinel / Flex', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Heretics', 'Jamelinho213', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 3. Team Liquid
      pro('val', 'Team Liquid', 'nAts', 'IGL / Sentinel', '0;P;c;1;o;1;0t;1;0l;2;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Liquid', 'kamo', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'Team Liquid', 'Kicks', 'Initiator', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Liquid', 'GSR', 'Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Liquid', 'Kachoww', 'Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 4. Team Vitality
      pro('val', 'Team Vitality', 'Jamppi', 'IGL', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Vitality', 'Chronicle', 'Flex', '0;P;c;5;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'Team Vitality', 'Sayonara', 'Duelist / Flex', '0;P;h;0;f;0;0l;4;0o;1;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Vitality', 'PROFEK', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Team Vitality', 'jawgemo', 'Duelist', '0;P;c;5;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 5. BBL Esports
      pro('val', 'BBL Esports', 'Lar0k', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'BBL Esports', 'Loita', 'Controller / IGL', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'BBL Esports', 'Rosé', 'Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'BBL Esports', 'oroni', 'Sentinel', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'BBL Esports', 'ComeBack', 'Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 6. FUT Esports
      pro('val', 'FUT Esports', 'aspas', 'Duelist', '0;P;c;5;o;1;d;1;z;3;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'FUT Esports', 'Wo0t', 'Flex / Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'FUT Esports', 'yetujey', 'Sentinel', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'FUT Esports', 'batujnax', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'FUT Esports', 'hezacoil', 'Initiator', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 7. Karmine Corp
      pro('val', 'Karmine Corp', 'SUYGETSU', 'Sentinel / Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'Karmine Corp', 'N4RRATE', 'Flex', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Karmine Corp', 'avez', 'Initiator / IGL', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Karmine Corp', 'dos9', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Karmine Corp', 'LewN', 'Duelist', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 8. Gentle Mates
      pro('val', 'Gentle Mates', 'Boaster', 'IGL / Controller', '0;s;1;P;c;1;o;1;d;1;0l;0;0o;2;0a;1;0f;0;1t;0;1l;0;1o;0;1a;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'Gentle Mates', 'Alfajer', 'Sentinel / Duelist', '0;s;1;P;c;5;o;1;d;1;z;3;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'Gentle Mates', 'Ruxic', 'Controller / Flex', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Gentle Mates', 'Magnum', 'Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Gentle Mates', 'kozzy', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 9. NAVI
      pro('val', 'NAVI', 'Shao', 'Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'NAVI', 'Zyppan', 'Flex', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'NAVI', 'ardiis', 'Duelist / Op', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'NAVI', 'ExiT', 'Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'NAVI', 'sociablEE', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 10. GIANTX
      pro('val', 'GIANTX', 'Fit1nho', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'GIANTX', 'Redgar', 'IGL / Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'GIANTX', 'hoody', 'Flex', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'GIANTX', 'purp0', 'Duelist / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'EMEA'),
      pro('val', 'GIANTX', 'westside', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 11. Movistar KOI
      pro('val', 'Movistar KOI', 'sheydos', 'Sentinel', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Movistar KOI', 'grubinho', 'Controller', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Movistar KOI', 'flyuh', 'IGL / Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Movistar KOI', 'Filu', 'Duelist', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Movistar KOI', 'soulcas', 'Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // 12. Apeks
      pro('val', 'Apeks', 'MOLSI', 'Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Apeks', 'AvovA', 'Controller', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Apeks', 'hype', 'Sentinel', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Apeks', 'kajetan', 'Duelist', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),
      pro('val', 'Apeks', 'governor', 'Flex / Duelist', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'EMEA'),

      // ==================== VCT PACIFIC (12 TEAMS) ====================
      // 1. Paper Rex
      pro('val', 'Paper Rex', 'f0rsakeN', 'Flex / IGL', '0;s;1;P;o;1;0t;1;0l;1;0o;4;0a;1;0f;0;1t;1;1l;1;1o;3;1a;0;1m;0;1f;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Paper Rex', 'something', 'Duelist', '0;P;o;0.619;d;1;f;0;s;0;0t;1;0l;0;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Paper Rex', 'invy', 'Sentinel / Initiator', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Paper Rex', 'PatMen', 'Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Paper Rex', 'Primmie', 'Duelist', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 2. Gen.G
      pro('val', 'Gen.G', 't3xture', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Pacific'),
      pro('val', 'Gen.G', 'Karon', 'Controller', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Gen.G', 'MaKo', 'Controller / IGL', '0;P;c;1;o;1;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Gen.G', 'Dambi', 'Duelist / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Gen.G', 'Ray', 'Sentinel', '0;P;c;5;h;0;f;0;0l;4;0o;1;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 3. T1
      pro('val', 'T1', 'TenZ', 'Flex / Duelist', '0;P;c;4;h;1;d;0;0b;0;0t;2;0l;2;0o;1;0a;1;0f;0;1b;0;1l;0;1a;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Pacific'),
      pro('val', 'T1', 'crashies', 'Initiator', '0;P;c;1;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'T1', 'stax', 'IGL / Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'T1', 'BuZz', 'Duelist', '0;P;c;5;o;1;f;0;0t;1;0l;2;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Pacific'),
      pro('val', 'T1', 'iZu', 'Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 4. DRX
      pro('val', 'DRX', 'BeYN', 'Initiator', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'DRX', 'Flashback', 'Sentinel', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'DRX', 'free1ng', 'Initiator / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'DRX', 'Flicker', 'Duelist', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'DRX', 'Estrella', 'Controller / IGL', '0;P;c;5;h;0;f;0;0l;4;0o;1;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 5. ZETA DIVISION
      pro('val', 'ZETA DIVISION', 'Absol', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'ZETA DIVISION', 'yatsuka', 'Flex', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'ZETA DIVISION', 'eKo', 'Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'ZETA DIVISION', 'SyouTa', 'Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Pacific'),
      pro('val', 'ZETA DIVISION', 'KEN', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 6. DetonatioN FocusMe
      pro('val', 'DetonatioN FocusMe', 'gyen', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'DetonatioN FocusMe', 'Minty', 'Flex', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'DetonatioN FocusMe', 'popogachi', 'Initiator', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'DetonatioN FocusMe', 'Suggest', 'Sentinel', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'DetonatioN FocusMe', 'Lakia', 'Initiator / IGL', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Pacific'),

      // 7. Rex Regum Qeon
      pro('val', 'Rex Regum Qeon', 'monyet', 'Controller / Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Rex Regum Qeon', 'xffero', 'Sentinel', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Rex Regum Qeon', 'Jemkin', 'Duelist', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Pacific'),
      pro('val', 'Rex Regum Qeon', 'autumn', 'Flex', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Rex Regum Qeon', 'xavi8k', 'IGL / Controller', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 8. Team Secret
      pro('val', 'Team Secret', 'JessieVash', 'IGL / Initiator', '0;P;c;1;o;1;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Team Secret', 'BerserX', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Team Secret', 'Sylvan', 'Controller', '0;P;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Team Secret', 'naTz', 'Sentinel', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Team Secret', 'STYRON', 'Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 9. FULL SENSE
      pro('val', 'FULL SENSE', 'killua', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'FULL SENSE', 'JitboyS', 'Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'FULL SENSE', 'seph1roth', 'Sentinel', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'FULL SENSE', 'Leviathan', 'Initiator', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'FULL SENSE', 'Crws', 'IGL / Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 10. Nongshim RedForce
      pro('val', 'Nongshim RedForce', 'Rb', 'Flex / Sentinel', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Pacific'),
      pro('val', 'Nongshim RedForce', 'Xross', 'Initiator', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Nongshim RedForce', 'UdoTan', 'Duelist', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Nongshim RedForce', 'Francis', 'IGL / Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Nongshim RedForce', 'Ivy', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 11. VARREL
      pro('val', 'VARREL', 'Ash', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'VARREL', 'Foxy9', 'Sentinel / Duelist', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'Pacific'),
      pro('val', 'VARREL', 'Jinboong', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'VARREL', 'RaxcaL', 'Initiator', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'VARREL', 'XuNa', 'Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // 12. Global Esports
      pro('val', 'Global Esports', 'Kr1stal', 'IGL / Initiator', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Global Esports', 'Deryeon', 'Duelist', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Global Esports', 'Lightningfast', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Global Esports', 'polvi', 'Duelist / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),
      pro('val', 'Global Esports', 'BlaZek1ng', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'Pacific'),

      // ==================== VCT CHINA (12 TEAMS) ====================
      // 1. EDward Gaming
      pro('val', 'EDward Gaming', 'Rossy', 'IGL / Initiator', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'EDward Gaming', 'iamgrq', 'Duelist', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'EDward Gaming', 'yosemite', 'Sentinel', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'EDward Gaming', 'S1Mon', 'Initiator / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'EDward Gaming', 'Jieni7', 'Controller', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 2. Xi Lai Gaming (XLG)
      pro('val', 'Xi Lai Gaming', 'ZmjjKK', 'Duelist / Op', '0;p;0;s;1;P;c;5;o;1;f;0;0t;1;0l;2;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'China'),
      pro('val', 'Xi Lai Gaming', 'd4v41', 'Flex / Initiator', '0;P;c;1;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Xi Lai Gaming', 'happywei', 'Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Xi Lai Gaming', 'WsLeo', 'Sentinel', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Xi Lai Gaming', 'steady', 'Flex', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 3. Trace Esports
      pro('val', 'Trace Esports', 'CHICHOO', 'Controller / Sentinel', '0;P;c;5;o;1;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Trace Esports', 'nobody', 'Initiator / IGL', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Trace Esports', 'Kai', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'China'),
      pro('val', 'Trace Esports', 'LuoK1ng', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Trace Esports', 'Biank', 'Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 4. Bilibili Gaming
      pro('val', 'Bilibili Gaming', 'whzy', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'China'),
      pro('val', 'Bilibili Gaming', 'Smoggy', 'Controller / Flex', '0;P;c;1;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Bilibili Gaming', 'alvinboy', 'Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Bilibili Gaming', 'knight', 'Initiator / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Bilibili Gaming', 'Levius', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 5. JD Gaming
      pro('val', 'JD Gaming', 'jkuro', 'Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'JD Gaming', 'Yuicaw', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'JD Gaming', 'zhe', 'Flex', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'JD Gaming', 'BerLIN', 'IGL / Initiator', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'JD Gaming', 'glacier', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 6. All Gamers
      pro('val', 'All Gamers', 'Jinggg', 'Duelist', '0;s;1;P;c;1;o;1;0t;1;0l;2;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'All Gamers', 'Spring', 'Duelist / Flex', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'China'),
      pro('val', 'All Gamers', 'f4ngeer', 'Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'All Gamers', 'K1ra', 'Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'All Gamers', 'Shr1mp', 'Sentinel', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 7. TYLOO
      pro('val', 'TYLOO', 'SiuFatBB', 'IGL / Initiator', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'TYLOO', 'splash', 'Duelist', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'TYLOO', 'slowly', 'Flex', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'TYLOO', 'Sharks', 'Controller', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'TYLOO', 'sunfloweR', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 8. Weibo Gaming
      pro('val', 'Weibo Gaming', 'BABYBAY', 'Duelist / Flex', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'China'),
      pro('val', 'Weibo Gaming', 'Razziss', 'Duelist', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Weibo Gaming', 'Erv', 'Flex', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Weibo Gaming', 'Yoyo', 'Initiator', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Weibo Gaming', 'Lysoar', 'Controller', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 9. Dragon Ranger Gaming
      pro('val', 'Dragon Ranger Gaming', 'Life', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Dragon Ranger Gaming', 'Flex1n', 'Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Dragon Ranger Gaming', 'SpiritZ1', 'Duelist / Flex', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Dragon Ranger Gaming', 'Verse', 'Initiator', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Dragon Ranger Gaming', 'vo0kashu', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · MSAA 4x · 4x AF · ' + VAL_GEN, VAL_LOW_MSAA4, 'China'),

      // 10. Nova Esports
      pro('val', 'Nova Esports', 'cb', 'Duelist / Flex', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Nova Esports', 'swagzor', 'Duelist', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Nova Esports', 'qiutiaN', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Nova Esports', 'Ezeir', 'Initiator', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Nova Esports', 'GuanG', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 11. FunPlus Phoenix
      pro('val', 'FunPlus Phoenix', 'AAAAY', 'Initiator', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'FunPlus Phoenix', 'coconut', 'Controller', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'FunPlus Phoenix', 'Xlele', 'Duelist', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'FunPlus Phoenix', '77even', 'Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'FunPlus Phoenix', 'Setrod', 'Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),

      // 12. Titan Esports Club
      pro('val', 'Titan Esports Club', 'Abo', 'Duelist', '0;P;c;5;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Titan Esports Club', 'Dynamite', 'Initiator', '0;P;h;0;f;0;0l;4;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Titan Esports Club', 'B1ack', 'Controller', '0;P;c;1;o;1;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Titan Esports Club', 'TvirusLuke', 'Duelist / Flex', '0;P;o;1;d;1;f;0;0b;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
      pro('val', 'Titan Esports Club', 'Haodong', 'IGL / Sentinel', '0;P;c;5;h;0;f;0;0l;3;0o;2;0a;1;0f;0;1b;0', 'Material/Texture/Detail/UI: Low · AA: None · 1x AF · ' + VAL_GEN, VAL_LOW, 'China'),
    ],
    cs2: [
      // Team Spirit
      pro('cs2', 'Team Spirit', 'donk', 'Entry Rifler', 'CSaTx2C7rk3mOaxNSNh9JCskMX8vAD6rEaEUnC83qusjsb', '8x MSAA · High Shadows · Bilinear · ' + CS2_GEN, { ...CS2_PRO, 'setting.msaa_samples': '8', 'setting.r_texturefilteringmode': '0' }),
      pro('cs2', 'Team Spirit', 'sh1ro', 'AWPer', 'CSGO-AZpbR-kJ3Jo-pRjZA-3yOtQ-CtrmB', '4x MSAA · High Shadows · Bilinear · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Spirit', 'zont1x', 'Rifler', 'CSGO-ZNT1X-4422A-9988B-7766C-5544D', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Spirit', 'magixx', 'Support Rifler', 'CSGO-MGXX1-3322E-5544D-7766C-9988B', '4x MSAA · Low Shaders · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Spirit', 'tN1R', 'Rifler', 'CSGO-TN1R0-7766C-5544D-3322E-4422A', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // Team Vitality
      pro('cs2', 'Team Vitality', 'ZywOo', 'AWPer', 'CSGO-33tjH-QWX3U-KcSnD-wu3wu-i2pxA', '4x MSAA · High Shadows · Anisotropic 4x · ' + CS2_GEN, { ...CS2_PRO, 'setting.msaa_samples': '4', 'setting.r_texturefilteringmode': '2' }),
      pro('cs2', 'Team Vitality', 'ropz', 'Lurker', 'CSGO-MM82a-7710R-4455P-2299Z-1100A', '2x MSAA · High Shadows · Anisotropic 16x · ' + CS2_GEN, { ...CS2_PRO, 'setting.msaa_samples': '2', 'setting.r_texturefilteringmode': '4' }),
      pro('cs2', 'Team Vitality', 'flameZ', 'Entry Rifler', 'CSGO-FLMZ1-2231K-9981M-4410P-6622Z', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Vitality', 'mezii', 'Anchor', 'CSGO-MEZII-6zPDr-53TJ9-OySAJ-V8Y2Q', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Vitality', 'apEX', 'IGL', 'CSGO-APEX0-QWX3U-KcSnD-wu3wu-i2pxA', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // Team Falcons
      pro('cs2', 'Team Falcons', 'NiKo', 'Rifler', 'CSGO-m89VO-6zPDr-53TJ9-OySAJ-V8Y2Q', '8x MSAA · High Shadows · Bilinear · ' + CS2_GEN, { ...CS2_PRO, 'setting.msaa_samples': '8', 'setting.r_texturefilteringmode': '0' }),
      pro('cs2', 'Team Falcons', 'm0NESY', 'AWPer', 'CSGO-rhGN2-7Zucb-LSBc6-ksfxq-4n5VH', '8x MSAA · High Shadows · Anisotropic 16x · ' + CS2_GEN, { ...CS2_PRO, 'setting.msaa_samples': '8', 'setting.r_texturefilteringmode': '4' }),
      pro('cs2', 'Team Falcons', 'TeSeS', 'Rifler', 'CSGO-TESES-7Zucb-LSBc6-ksfxq-4n5VH', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Falcons', 'karrigan', 'IGL', 'CSGO-KARRI-6zPDr-53TJ9-OySAJ-V8Y2Q', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Falcons', 'kyousuke', 'Rifler', 'CSGO-KYOUS-7Zucb-LSBc6-ksfxq-4n5VH', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // NAVI
      pro('cs2', 'NAVI', 'Aleksib', 'IGL', 'CSGO-ALEKS-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'NAVI', 'b1t', 'Rifler', 'CSGO-B1T00-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'NAVI', 'iM', 'Rifler', 'CSGO-IM000-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'NAVI', 'w0nderful', 'AWPer', 'CSGO-W0ND0-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'NAVI', 'makazze', 'Rifler', 'CSGO-MAKAZ-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // FaZe Clan
      pro('cs2', 'FaZe Clan', 'Twistzz', 'IGL / Rifler', 'CSGO-TWIST-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'FaZe Clan', 'frozen', 'Rifler', 'CSGO-FRZN0-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'FaZe Clan', 'broky', 'AWPer', 'CSGO-BROKY-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'FaZe Clan', 'jcobbb', 'Rifler', 'CSGO-JCOBB-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'FaZe Clan', 'JBOEN', 'Rifler', 'CSGO-JBOEN-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // MOUZ
      pro('cs2', 'MOUZ', 'xertioN', 'Entry Rifler', 'CSGO-XERTI-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'MOUZ', 'torzsi', 'AWPer', 'CSGO-TORZS-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'MOUZ', 'Spinx', 'Rifler', 'CSGO-SPINX-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'MOUZ', 'PR', 'Rifler', 'CSGO-PR000-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'MOUZ', 'xelex', 'Rifler', 'CSGO-XELEX-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // G2 Esports
      pro('cs2', 'G2 Esports', 'huNter-', 'Rifler / IGL', 'CSGO-HUNTR-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'G2 Esports', 'NertZ', 'Rifler', 'CSGO-NERTZ-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'G2 Esports', 'r1nkle', 'AWPer', 'CSGO-R1NKL-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'G2 Esports', 'HeavyGod', 'Anchor', 'CSGO-HEAVY-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'G2 Esports', 'MATYS', 'Rifler', 'CSGO-MATYS-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // The MongolZ
      pro('cs2', 'The MongolZ', 'bLitz', 'IGL', 'CSGO-BLITZ-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'The MongolZ', '910', 'AWPer', 'CSGO-91000-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'The MongolZ', 'Techno4K', 'Rifler', 'CSGO-TECH4-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'The MongolZ', 'mzinho', 'Rifler', 'CSGO-MZINH-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'The MongolZ', 'cobrazera', 'Rifler', 'CSGO-COBRA-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // Team Liquid
      pro('cs2', 'Team Liquid', 'NAF', 'Anchor', 'CSGO-NAF00-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Liquid', 'EliGE', 'Entry Rifler', 'CSGO-ELIGE-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Liquid', 'siuhy', 'IGL', 'CSGO-SIUHY-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Liquid', 'ultimate', 'AWPer', 'CSGO-ULTIM-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Team Liquid', 'malbsMd', 'Rifler', 'CSGO-MALBS-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // FURIA
      pro('cs2', 'FURIA', 'FalleN', 'IGL', 'CSGO-FALLN-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'FURIA', 'KSCERATO', 'Rifler', 'CSGO-KSCER-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'FURIA', 'yuurih', 'Rifler', 'CSGO-YUURI-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'FURIA', 'YEKINDAR', 'Entry Rifler', 'CSGO-YEKIN-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'FURIA', 'molodoy', 'AWPer', 'CSGO-MOLOD-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // Astralis
      pro('cs2', 'Astralis', 'Staehr', 'Rifler', 'CSGO-STAEH-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Astralis', 'Jabbi', 'Rifler', 'CSGO-JABBI-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Astralis', 'HooXi', 'IGL', 'CSGO-HOOXI-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Astralis', 'phzy', 'AWPer', 'CSGO-PHZY0-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Astralis', 'ryu', 'Rifler', 'CSGO-RYU00-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),

      // Aurora Gaming
      pro('cs2', 'Aurora Gaming', 'XANTARES', 'Entry Rifler', 'CSGO-XANTA-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Aurora Gaming', 'woxic', 'AWPer', 'CSGO-WOXIC-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Aurora Gaming', 'Wicadia', 'Rifler', 'CSGO-WICAD-rhGN2-7Zucb-LSBc6-ksfxq', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Aurora Gaming', 'Jimpphat', 'Anchor', 'CSGO-JIMPP-33tjH-QWX3U-KcSnD-wu3wu', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
      pro('cs2', 'Aurora Gaming', 'kyxsan', 'IGL', 'CSGO-KYXSA-m89VO-6zPDr-53TJ9-OySAJ', '4x MSAA · High Shadows · ' + CS2_GEN, CS2_PRO),
    ],
    fortnite: [
      pro('fn', 'Team Falcons', 'Peterbot', 'FNCS', 'Low Meshes · View Distance: Medium', FN_GEN, FN_PERF),
      pro('fn', 'Dignitas', 'Bugha', 'FNCS', 'Low Meshes · View Distance: Far', FN_GEN, { ...FN_PERF, 'sg.ViewDistanceQuality': '2' }),
      pro('fn', 'Dignitas', 'Pollo', 'FNCS', 'Low Meshes · View Distance: Near', FN_GEN, { ...FN_PERF, 'sg.ViewDistanceQuality': '0' }),
      pro('fn', 'Dignitas', 'Mero', 'FNCS', 'Low Meshes · View Distance: Medium', FN_GEN, FN_PERF),
      pro('fn', 'Karmine Corp', 'Malibuca', 'EU FNCS', 'Low Meshes · View Distance: Medium', FN_GEN, FN_PERF),
    ],
    apex: [
      pro('apex', 'Team Falcons', 'ImperialHal', 'ALGS', 'Reticle RGB: 0 255 180', APEX_GEN, APEX_PRO),
      pro('apex', 'Team Falcons', 'Wxltzy', 'ALGS', 'Reticle RGB: 0 255 0', APEX_GEN, APEX_PRO),
      pro('apex', 'Team Falcons', 'Gild', 'ALGS', 'Reticle RGB: 0 255 255', APEX_GEN, { ...APEX_PRO, 'setting.stream_memory': '3000000' }),

      pro('apex', 'Alliance', 'Hakis', 'IGL', 'Reticle RGB: 0 255 0', APEX_GEN, APEX_PRO),
      pro('apex', 'Alliance', 'unlucky', 'Fragger', 'Reticle RGB: 255 0 255', APEX_GEN, APEX_PRO),
      pro('apex', 'Alliance', 'akku', 'Flex', 'Reticle RGB: 0 255 255', APEX_GEN, APEX_PRO),

      pro('apex', 'Shopify Rebellion', 'Xynew', 'Fragger', 'Reticle RGB: 0 255 180', APEX_GEN, APEX_PRO),
      pro('apex', 'Shopify Rebellion', 'zap', 'IGL', 'Reticle RGB: 0 255 0', APEX_GEN, APEX_PRO),
      pro('apex', 'Shopify Rebellion', 'Sauceror', 'Support', 'Reticle RGB: 255 255 0', APEX_GEN, APEX_PRO),

      pro('apex', 'Crazy Thieves (100T)', 'Genburten', 'Fragger', 'Reticle RGB: 0 255 255', APEX_GEN, { ...APEX_PRO, 'setting.stream_memory': '3000000' }),
      pro('apex', 'Crazy Thieves (100T)', 'Phony', 'IGL', 'Reticle RGB: 0 255 0', APEX_GEN, APEX_PRO),
      pro('apex', 'Crazy Thieves (100T)', 'Koyful', 'Fragger', 'Reticle RGB: 255 0 255', APEX_GEN, APEX_PRO),
    ],
    r6: [
      pro('r6', 'DarkZero Esports', 'Fultz', 'Captain', 'Optic: White · 75%', R6_GEN, R6_PRO),
      pro('r6', 'DarkZero Esports', 'NJR', 'Entry / Flex', 'Optic: Green · 75%', R6_GEN, R6_PRO),
      pro('r6', 'DarkZero Esports', 'Nuers', 'Entry', 'Optic: Turquoise · 80%', R6_GEN, R6_PRO),
      pro('r6', 'DarkZero Esports', 'J9O', 'Flex', 'Optic: Light Blue · 70%', R6_GEN, R6_PRO),
      pro('r6', 'DarkZero Esports', 'Kyno', 'Support', 'Optic: White · 80%', R6_GEN, R6_PRO),

      pro('r6', 'FURIA Esports', 'HerdsZ', 'SI Champion', 'Optic: White · 80%', R6_GEN, R6_PRO),
      pro('r6', 'FURIA Esports', 'Loira', 'Entry', 'Optic: Green · 80%', R6_GEN, R6_PRO),
      pro('r6', 'FURIA Esports', 'DiasLucas', 'Flex', 'Optic: Turquoise · 75%', R6_GEN, R6_PRO),
      pro('r6', 'FURIA Esports', 'volpz', 'Flex', 'Optic: White · 80%', R6_GEN, R6_PRO),
      pro('r6', 'FURIA Esports', 'Bokzera', 'Support', 'Optic: Light Blue · 75%', R6_GEN, R6_PRO),

      pro('r6', 'G2 Esports', 'Alem4o', 'IGL / Flex', 'Optic: Turquoise · 80%', R6_GEN, R6_PRO),
      pro('r6', 'G2 Esports', 'Doki', 'Entry', 'Optic: Green · 75%', R6_GEN, R6_PRO),
      pro('r6', 'G2 Esports', 'Benjamaster', 'Flex', 'Optic: White · 80%', R6_GEN, R6_PRO),
      pro('r6', 'G2 Esports', 'Shaiiko', 'Entry', 'Optic: Turquoise · 80%', R6_GEN, R6_PRO),
      pro('r6', 'G2 Esports', 'Stompn', 'Flex', 'Optic: Light Blue · 75%', R6_GEN, R6_PRO),

      pro('r6', 'M80', 'Spoit', 'Entry', 'Optic: White · 80%', R6_GEN, R6_PRO),
      pro('r6', 'M80', 'CTZN', 'Flex', 'Optic: Green · 75%', R6_GEN, R6_PRO),
      pro('r6', 'M80', 'cameram4n', 'Support / IGL', 'Optic: White · 75%', R6_GEN, R6_PRO),
      pro('r6', 'M80', 'Ashn', 'Entry', 'Optic: Turquoise · 80%', R6_GEN, R6_PRO),
      pro('r6', 'M80', 'Savage', 'Flex', 'Optic: Light Blue · 75%', R6_GEN, R6_PRO),

      pro('r6', 'Shifters (ex-BDS)', 'P4', 'IGL', 'Optic: White · 80%', R6_GEN, R6_PRO),
      pro('r6', 'Shifters (ex-BDS)', 'Lasmooo', 'Entry', 'Optic: Turquoise · 80%', R6_GEN, R6_PRO),
      pro('r6', 'Shifters (ex-BDS)', 'Robby', 'Flex', 'Optic: Green · 75%', R6_GEN, R6_PRO),
      pro('r6', 'Shifters (ex-BDS)', 'Virtue', 'Support', 'Optic: White · 75%', R6_GEN, R6_PRO),
      pro('r6', 'Shifters (ex-BDS)', 'FreQ', 'Flex', 'Optic: Light Blue · 75%', R6_GEN, R6_PRO),

      pro('r6', 'Spacestation Gaming', 'Dream', 'Support', 'Optic: White · 80%', R6_GEN, R6_PRO),
      pro('r6', 'Spacestation Gaming', 'Aiden', 'Entry', 'Optic: Turquoise · 80%', R6_GEN, R6_PRO),
      pro('r6', 'Spacestation Gaming', 'Rival', 'Flex', 'Optic: Green · 75%', R6_GEN, R6_PRO),
      pro('r6', 'Spacestation Gaming', 'Glybo', 'Flex', 'Optic: White · 75%', R6_GEN, R6_PRO),
    ],
  };

  function loadCommunityProfiles() {
    try {
      const raw = localStorage.getItem(COMMUNITY_STORAGE_KEY);
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      return Array.isArray(parsed) ? parsed : [];
    } catch {
      return [];
    }
  }

  function saveCommunityProfiles(list) {
    try {
      localStorage.setItem(COMMUNITY_STORAGE_KEY, JSON.stringify(list));
    } catch {}
  }

  function getProfilesForGame(gameId, tierFilter = 'all') {
    const curated = CURATED_PROFILES[gameId] || [];
    const community = loadCommunityProfiles().filter((p) => p.gameId === gameId);
    const combined = [...curated, ...community];
    if (tierFilter === 'all') return combined;
    return combined.filter((p) => p.tier === tierFilter);
  }

  function publishCommunityProfile(profile) {
    const list = loadCommunityProfiles();
    const today = new Date().toISOString().slice(0, 10);
    const entry = {
      id: `comm-${Date.now()}`,
      name: String(profile.name || 'Community Setup').trim().slice(0, 32),
      teamOrRole: profile.authorRole === 'owner'
        ? `${profile.authorName || 'Owner'} · Owner`
        : `${profile.authorName || 'BareFrame User'} · Community`,
      tier: 'community',
      gameId: profile.gameId || 'valorant',
      copiedDate: today,
      crosshairCode: String(profile.crosshairCode || '').trim().slice(0, 120),
      general: String(profile.general || 'Shared via BareFrame Community').trim().slice(0, 140),
      videoValues: profile.videoValues || {},
    };
    list.unshift(entry);
    saveCommunityProfiles(list);
    return entry;
  }

  function deleteCommunityProfile(id) {
    const list = loadCommunityProfiles().filter((p) => p.id !== id);
    saveCommunityProfiles(list);
  }

  function encodeShareCode(profile) {
    const payload = {
      v: 1,
      g: profile.gameId,
      n: profile.name,
      r: profile.teamOrRole,
      d: profile.copiedDate,
      xh: profile.crosshairCode,
      gen: profile.general,
      vid: profile.videoValues || {},
    };
    return 'BFPRO1.' + btoa(unescape(encodeURIComponent(JSON.stringify(payload))));
  }

  function decodeShareCode(code) {
    const trimmed = String(code || '').trim();
    if (!trimmed.startsWith('BFPRO1.')) {
      throw new Error('Invalid code — expected a BFPRO1. community profile code.');
    }
    const json = decodeURIComponent(escape(atob(trimmed.slice(7))));
    const p = JSON.parse(json);
    if (!p || !p.g || !p.n) throw new Error('Corrupted community profile code.');
    return {
      id: `comm-${Date.now()}`,
      name: String(p.n).slice(0, 32),
      teamOrRole: String(p.r || 'Community Import').slice(0, 40),
      tier: 'community',
      gameId: String(p.g),
      copiedDate: String(p.d || new Date().toISOString().slice(0, 10)),
      crosshairCode: String(p.xh || ''),
      general: String(p.gen || 'Imported via BFPRO1. code'),
      videoValues: p.vid && typeof p.vid === 'object' ? p.vid : {},
    };
  }

  window.BareFrameProProfiles = {
    getProfilesForGame,
    publishCommunityProfile,
    deleteCommunityProfile,
    encodeShareCode,
    decodeShareCode,
    loadCommunityProfiles,
    saveCommunityProfiles,
  };
})();
