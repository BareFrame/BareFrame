const fs = require('fs');
const os = require('os');
const path = require('path');
const { runPS, runPSJson } = require('./ps');
const { getGameProfile } = require('./games');
const { BACKUP_ROOT } = require('./tweaks');

const STATE_FILE = path.join(process.env.LOCALAPPDATA || os.homedir(), 'BareFrame', 'gpu3d-state.json');

function readSavedState() {
  try {
    if (fs.existsSync(STATE_FILE)) return JSON.parse(fs.readFileSync(STATE_FILE, 'utf8'));
  } catch {}
  return {};
}

function writeSavedState(data) {
  try {
    fs.mkdirSync(path.dirname(STATE_FILE), { recursive: true });
    fs.writeFileSync(STATE_FILE, JSON.stringify(data, null, 2), 'utf8');
  } catch {}
}

// Verified official NVIDIA DRS Setting IDs (validated directly against nvapi64.dll)
const NV_IDS = {
  POWER_MODE: 0x1057eb71,          // Power management mode (0x5=Normal, 0x1=Prefer max performance)
  LOW_LATENCY_ULL: 0x0005f543,     // Low Latency Mode (0=Off, 1=On, 2=Ultra)
  MAX_PRERENDER: 0x007ba09e,       // Maximum pre-rendered frames (0=App, 1=1 frame)
  VSYNC: 0x00a879cf,               // Vertical Sync (0x60925292=App, 0x08416747=Force Off, 0x47814940=Force On)
  TEX_QUALITY: 0x00ce2691,         // Texture filtering - Quality (0x14=High Perf, 0x0A=Perf, 0x00=Quality, 0xFFFFFFF6=High Quality)
  TRILINEAR_OPT: 0x002ecaf2,       // Texture filtering - Trilinear opt (0x0=On, 0x1=Off)
  ANISO_SAMPLE_OPT: 0x00e73211,    // Texture filtering - Anisotropic sample opt (0x0=Off, 0x1=On)
  NEG_LOD_BIAS: 0x0019bb68,        // Texture filtering - Negative LOD bias (0x0=Allow, 0x1=Clamp)
  ANISO_MODE: 0x10d2bb16,          // Anisotropic filtering mode (0x0=App, 0x1=User-defined)
  ANISO_LEVEL: 0x101e61a9,         // Anisotropic filtering setting (0x1=Off/1x, 0x10=16x)
  AA_MODE: 0x107efc5b,             // Antialiasing - Mode (0x0=App, 0x1=Override/Off)
  AA_GAMMA: 0x107d639d,            // Antialiasing - Gamma correction (0x0=Off, 0x1=On)
  AA_TRANSPARENCY: 0x10d48a85,     // Antialiasing - Transparency (0x0=Off)
  FXAA: 0x1074c972,                // Enable FXAA (0x0=Off)
  AMBIENT_OCCLUSION: 0x00667329,   // Ambient Occlusion (0x0=Off)
  THREADED_OPT: 0x20c1221e,        // Threaded optimization (0x0=Auto, 0x1=On, 0x2=Off)
  PREF_REFRESH: 0x0064b541,        // Preferred refresh rate (0x0=App, 0x1=Highest available)
  TRIPLE_BUFFER: 0x20fdd1f9,       // Triple buffering (0x0=Off)
  SHADER_CACHE_SIZE: 0x00ac8497,   // Shader disk cache max size (0xFFFFFFFF=Unlimited, 0x2800=10GB, 0=Default)
};

const PRESET_META = [
  {
    id: 'ultra_low',
    name: 'Ultra low',
    tag: 'Max FPS & lowest latency',
    badgeClass: 'pill-red',
    summary: 'Applies maximum-FPS, lowest-latency settings globally across your 3D control panel, with engine-specific adjustments for your active game.',
  },
  {
    id: 'low',
    name: 'Low',
    tag: 'Competitive clarity',
    badgeClass: 'pill-blue',
    summary: 'Keeps low latency and high FPS globally while clamping texture shimmer so distant targets stay sharp.',
  },
  {
    id: 'stock',
    name: 'Stock',
    tag: 'Driver defaults',
    badgeClass: 'pill-neutral',
    summary: 'Restores official NVIDIA, AMD, or Intel Global 3D factory defaults and clears BareFrame overrides cleanly.',
  },
  {
    id: 'native',
    name: 'Native',
    tag: 'Full fidelity + low lag',
    badgeClass: 'pill-opt',
    summary: 'Full High Quality filtering and 16x anisotropic clarity globally while keeping low latency and maximum GPU performance clocks.',
  },
];

// Base Global 3D presets per GPU vendor
const VENDOR_PRESETS = {
  nvidia: {
    label: 'NVIDIA GeForce',
    driverName: 'NVIDIA Control Panel — Global Settings (NVAPI DRS)',
    presets: {
      ultra_low: [
        { key: 'low_latency', label: 'Low Latency Mode', value: 'Ultra', id: NV_IDS.LOW_LATENCY_ULL, dword: 2 },
        { key: 'prerender', label: 'Max pre-rendered frames', value: '1', id: NV_IDS.MAX_PRERENDER, dword: 1 },
        { key: 'power', label: 'Power management mode', value: 'Prefer maximum performance', id: NV_IDS.POWER_MODE, dword: 1 },
        { key: 'tex_quality', label: 'Texture filtering - Quality', value: 'High performance', id: NV_IDS.TEX_QUALITY, dword: 0x14 },
        { key: 'trilinear', label: 'Texture filtering - Trilinear optimization', value: 'On', id: NV_IDS.TRILINEAR_OPT, dword: 0 },
        { key: 'aniso_opt', label: 'Texture filtering - Anisotropic sample opt.', value: 'On', id: NV_IDS.ANISO_SAMPLE_OPT, dword: 1 },
        { key: 'neg_lod', label: 'Texture filtering - Negative LOD bias', value: 'Allow', id: NV_IDS.NEG_LOD_BIAS, dword: 0 },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Off', id: NV_IDS.ANISO_MODE, dword: 1, extra: { id: NV_IDS.ANISO_LEVEL, dword: 1 } },
        { key: 'aa_mode', label: 'Antialiasing - Mode & FXAA', value: 'Off', id: NV_IDS.AA_MODE, dword: 1, extra: { id: NV_IDS.FXAA, dword: 0 } },
        { key: 'aa_gamma', label: 'Antialiasing - Gamma & Transparency', value: 'Off', id: NV_IDS.AA_GAMMA, dword: 0, extra: { id: NV_IDS.AA_TRANSPARENCY, dword: 0 } },
        { key: 'ao', label: 'Ambient Occlusion', value: 'Off', id: NV_IDS.AMBIENT_OCCLUSION, dword: 0 },
        { key: 'vsync', label: 'Vertical sync & Triple buffering', value: 'Off', id: NV_IDS.VSYNC, dword: 0x08416747, extra: { id: NV_IDS.TRIPLE_BUFFER, dword: 0 } },
        { key: 'threaded', label: 'Threaded optimization', value: 'Auto', id: NV_IDS.THREADED_OPT, dword: 0 },
        { key: 'refresh', label: 'Preferred refresh rate', value: 'Highest available', id: NV_IDS.PREF_REFRESH, dword: 1 },
        { key: 'shader_cache', label: 'Shader Cache Size', value: 'Unlimited', id: NV_IDS.SHADER_CACHE_SIZE, dword: 0xffffffff },
      ],
      low: [
        { key: 'low_latency', label: 'Low Latency Mode', value: 'On', id: NV_IDS.LOW_LATENCY_ULL, dword: 1 },
        { key: 'prerender', label: 'Max pre-rendered frames', value: '1', id: NV_IDS.MAX_PRERENDER, dword: 1 },
        { key: 'power', label: 'Power management mode', value: 'Prefer maximum performance', id: NV_IDS.POWER_MODE, dword: 1 },
        { key: 'tex_quality', label: 'Texture filtering - Quality', value: 'Performance', id: NV_IDS.TEX_QUALITY, dword: 0x0a },
        { key: 'trilinear', label: 'Texture filtering - Trilinear optimization', value: 'On', id: NV_IDS.TRILINEAR_OPT, dword: 0 },
        { key: 'aniso_opt', label: 'Texture filtering - Anisotropic sample opt.', value: 'On', id: NV_IDS.ANISO_SAMPLE_OPT, dword: 1 },
        { key: 'neg_lod', label: 'Texture filtering - Negative LOD bias', value: 'Clamp', id: NV_IDS.NEG_LOD_BIAS, dword: 1 },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Application-controlled', id: NV_IDS.ANISO_MODE, dword: 0 },
        { key: 'aa_mode', label: 'Antialiasing - Mode & FXAA', value: 'App-controlled / FXAA Off', id: NV_IDS.AA_MODE, dword: 0, extra: { id: NV_IDS.FXAA, dword: 0 } },
        { key: 'aa_gamma', label: 'Antialiasing - Gamma & Transparency', value: 'Off', id: NV_IDS.AA_GAMMA, dword: 0, extra: { id: NV_IDS.AA_TRANSPARENCY, dword: 0 } },
        { key: 'ao', label: 'Ambient Occlusion', value: 'Off', id: NV_IDS.AMBIENT_OCCLUSION, dword: 0 },
        { key: 'vsync', label: 'Vertical sync & Triple buffering', value: 'Off', id: NV_IDS.VSYNC, dword: 0x08416747, extra: { id: NV_IDS.TRIPLE_BUFFER, dword: 0 } },
        { key: 'threaded', label: 'Threaded optimization', value: 'Auto', id: NV_IDS.THREADED_OPT, dword: 0 },
        { key: 'refresh', label: 'Preferred refresh rate', value: 'Highest available', id: NV_IDS.PREF_REFRESH, dword: 1 },
        { key: 'shader_cache', label: 'Shader Cache Size', value: '10 GB', id: NV_IDS.SHADER_CACHE_SIZE, dword: 0x00002800 },
      ],
      stock: [
        { key: 'low_latency', label: 'Low Latency Mode', value: 'Driver default (Off)', id: NV_IDS.LOW_LATENCY_ULL, dword: 0 },
        { key: 'prerender', label: 'Max pre-rendered frames', value: 'Use 3D application setting', id: NV_IDS.MAX_PRERENDER, dword: 0 },
        { key: 'power', label: 'Power management mode', value: 'Normal', id: NV_IDS.POWER_MODE, dword: 5 },
        { key: 'tex_quality', label: 'Texture filtering - Quality', value: 'Quality', id: NV_IDS.TEX_QUALITY, dword: 0 },
        { key: 'trilinear', label: 'Texture filtering - Trilinear optimization', value: 'On (default)', id: NV_IDS.TRILINEAR_OPT, dword: 0 },
        { key: 'aniso_opt', label: 'Texture filtering - Anisotropic sample opt.', value: 'Off (default)', id: NV_IDS.ANISO_SAMPLE_OPT, dword: 0 },
        { key: 'neg_lod', label: 'Texture filtering - Negative LOD bias', value: 'Allow (default)', id: NV_IDS.NEG_LOD_BIAS, dword: 0 },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Application-controlled', id: NV_IDS.ANISO_MODE, dword: 0 },
        { key: 'aa_mode', label: 'Antialiasing - Mode & FXAA', value: 'Application-controlled', id: NV_IDS.AA_MODE, dword: 0, extra: { id: NV_IDS.FXAA, dword: 0 } },
        { key: 'aa_gamma', label: 'Antialiasing - Gamma & Transparency', value: 'Driver default', id: NV_IDS.AA_GAMMA, dword: 1, extra: { id: NV_IDS.AA_TRANSPARENCY, dword: 0 } },
        { key: 'ao', label: 'Ambient Occlusion', value: 'Driver default (Off)', id: NV_IDS.AMBIENT_OCCLUSION, dword: 0 },
        { key: 'vsync', label: 'Vertical sync & Triple buffering', value: 'Use 3D application setting', id: NV_IDS.VSYNC, dword: 0x60925292, extra: { id: NV_IDS.TRIPLE_BUFFER, dword: 0 } },
        { key: 'threaded', label: 'Threaded optimization', value: 'Auto', id: NV_IDS.THREADED_OPT, dword: 0 },
        { key: 'refresh', label: 'Preferred refresh rate', value: 'Application-controlled', id: NV_IDS.PREF_REFRESH, dword: 0 },
        { key: 'shader_cache', label: 'Shader Cache Size', value: 'Driver default', id: NV_IDS.SHADER_CACHE_SIZE, dword: 0 },
      ],
      native: [
        { key: 'low_latency', label: 'Low Latency Mode', value: 'On', id: NV_IDS.LOW_LATENCY_ULL, dword: 1 },
        { key: 'power', label: 'Power management mode', value: 'Prefer maximum performance', id: NV_IDS.POWER_MODE, dword: 1 },
        { key: 'tex_quality', label: 'Texture filtering - Quality', value: 'High quality', id: NV_IDS.TEX_QUALITY, dword: 0xfffffff6 },
        { key: 'trilinear', label: 'Texture filtering - Trilinear optimization', value: 'Off (pure trilinear)', id: NV_IDS.TRILINEAR_OPT, dword: 1 },
        { key: 'aniso_opt', label: 'Texture filtering - Anisotropic sample opt.', value: 'Off (full sampling)', id: NV_IDS.ANISO_SAMPLE_OPT, dword: 0 },
        { key: 'neg_lod', label: 'Texture filtering - Negative LOD bias', value: 'Clamp', id: NV_IDS.NEG_LOD_BIAS, dword: 1 },
        { key: 'aniso', label: 'Anisotropic filtering', value: '16x', id: NV_IDS.ANISO_MODE, dword: 1, extra: { id: NV_IDS.ANISO_LEVEL, dword: 16 } },
        { key: 'aa_mode', label: 'Antialiasing - Mode & FXAA', value: 'App-controlled / FXAA Off', id: NV_IDS.AA_MODE, dword: 0, extra: { id: NV_IDS.FXAA, dword: 0 } },
        { key: 'aa_gamma', label: 'Antialiasing - Gamma & Transparency', value: 'On / App-controlled', id: NV_IDS.AA_GAMMA, dword: 1, extra: { id: NV_IDS.AA_TRANSPARENCY, dword: 0 } },
        { key: 'vsync', label: 'Vertical sync', value: 'Use 3D application setting', id: NV_IDS.VSYNC, dword: 0x60925292 },
        { key: 'threaded', label: 'Threaded optimization', value: 'Auto', id: NV_IDS.THREADED_OPT, dword: 0 },
        { key: 'refresh', label: 'Preferred refresh rate', value: 'Highest available', id: NV_IDS.PREF_REFRESH, dword: 1 },
        { key: 'shader_cache', label: 'Shader Cache Size', value: 'Unlimited', id: NV_IDS.SHADER_CACHE_SIZE, dword: 0xffffffff },
      ],
    },
  },

  amd: {
    label: 'AMD Radeon',
    driverName: 'AMD Software: Adrenalin — Global Graphics (UMD)',
    presets: {
      ultra_low: [
        { key: 'antilag', label: 'Radeon Anti-Lag', value: 'Enabled', regKey: 'AntiLag_DEF', regVal: '1', regType: 'String' },
        { key: 'tfq', label: 'Texture filtering quality', value: 'Performance', regKey: 'TFQ', regVal: '2', regType: 'String' },
        { key: 'surface_opt', label: 'Surface format optimization', value: 'Enabled', regKey: 'SurfaceFormatReplacements', regVal: '1', regType: 'String' },
        { key: 'tessellation', label: 'Tessellation mode', value: 'Override off', regKey: 'Tessellation_OPTION', regVal: '2', regType: 'String', extraReg: { key: 'Tessellation', val: '0' } },
        { key: 'vsync', label: 'Wait for vertical refresh', value: 'Always off', regKey: 'VSyncControl', regVal: '0', regType: 'String' },
        { key: 'flip_queue', label: 'Flip queue size', value: '1 frame', regKey: 'FlipQueueSize', regVal: '1', regType: 'HexByte' },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Off (application-controlled)', regKey: 'AnisoType', regVal: '0', regType: 'String' },
        { key: 'shader_cache', label: 'Shader cache', value: 'On', regKey: 'ShaderCache', regVal: '2', regType: 'HexByte' },
        { key: 'ulps', label: 'Ultra Low Power State (ULPS)', value: 'Disabled', regKey: 'EnableUlps', regVal: 0, regType: 'RootDWord' },
      ],
      low: [
        { key: 'antilag', label: 'Radeon Anti-Lag', value: 'Enabled', regKey: 'AntiLag_DEF', regVal: '1', regType: 'String' },
        { key: 'tfq', label: 'Texture filtering quality', value: 'Standard', regKey: 'TFQ', regVal: '1', regType: 'String' },
        { key: 'surface_opt', label: 'Surface format optimization', value: 'Enabled', regKey: 'SurfaceFormatReplacements', regVal: '1', regType: 'String' },
        { key: 'tessellation', label: 'Tessellation mode', value: 'AMD optimized', regKey: 'Tessellation_OPTION', regVal: '0', regType: 'String' },
        { key: 'vsync', label: 'Wait for vertical refresh', value: 'Off unless app specifies', regKey: 'VSyncControl', regVal: '1', regType: 'String' },
        { key: 'flip_queue', label: 'Flip queue size', value: '1 frame', regKey: 'FlipQueueSize', regVal: '1', regType: 'HexByte' },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Application-controlled', regKey: 'AnisoType', regVal: '0', regType: 'String' },
        { key: 'shader_cache', label: 'Shader cache', value: 'AMD optimized', regKey: 'ShaderCache', regVal: '1', regType: 'HexByte' },
        { key: 'ulps', label: 'Ultra Low Power State (ULPS)', value: 'Disabled', regKey: 'EnableUlps', regVal: 0, regType: 'RootDWord' },
      ],
      stock: [
        { key: 'antilag', label: 'Radeon Anti-Lag', value: 'Driver default', regKey: 'AntiLag_DEF', regVal: '0', regType: 'String' },
        { key: 'tfq', label: 'Texture filtering quality', value: 'Standard (default)', regKey: 'TFQ', regVal: '1', regType: 'String' },
        { key: 'surface_opt', label: 'Surface format optimization', value: 'Default', regKey: 'SurfaceFormatReplacements', regVal: '1', regType: 'String' },
        { key: 'tessellation', label: 'Tessellation mode', value: 'AMD optimized', regKey: 'Tessellation_OPTION', regVal: '0', regType: 'String' },
        { key: 'vsync', label: 'Wait for vertical refresh', value: 'Off unless app specifies', regKey: 'VSyncControl', regVal: '1', regType: 'String' },
        { key: 'flip_queue', label: 'Flip queue size', value: 'Default (3)', regKey: 'FlipQueueSize', regVal: '3', regType: 'HexByte' },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Application-controlled', regKey: 'AnisoType', regVal: '0', regType: 'String' },
        { key: 'shader_cache', label: 'Shader cache', value: 'AMD optimized', regKey: 'ShaderCache', regVal: '1', regType: 'HexByte' },
        { key: 'ulps', label: 'Ultra Low Power State (ULPS)', value: 'Default (Enabled)', regKey: 'EnableUlps', regVal: 1, regType: 'RootDWord' },
      ],
      native: [
        { key: 'antilag', label: 'Radeon Anti-Lag', value: 'Enabled', regKey: 'AntiLag_DEF', regVal: '1', regType: 'String' },
        { key: 'tfq', label: 'Texture filtering quality', value: 'High quality', regKey: 'TFQ', regVal: '0', regType: 'String' },
        { key: 'surface_opt', label: 'Surface format optimization', value: 'Disabled (full precision)', regKey: 'SurfaceFormatReplacements', regVal: '0', regType: 'String' },
        { key: 'tessellation', label: 'Tessellation mode', value: 'Use application settings', regKey: 'Tessellation_OPTION', regVal: '1', regType: 'String' },
        { key: 'vsync', label: 'Wait for vertical refresh', value: 'Use application settings', regKey: 'VSyncControl', regVal: '1', regType: 'String' },
        { key: 'aniso', label: 'Anisotropic filtering', value: '16x', regKey: 'AnisoType', regVal: '2', regType: 'String', extraReg: { key: 'AnisoDegree', val: '16' } },
        { key: 'shader_cache', label: 'Shader cache', value: 'AMD optimized', regKey: 'ShaderCache', regVal: '1', regType: 'HexByte' },
        { key: 'ulps', label: 'Ultra Low Power State (ULPS)', value: 'Disabled', regKey: 'EnableUlps', regVal: 0, regType: 'RootDWord' },
      ],
    },
  },

  intel: {
    label: 'Intel Arc / Graphics',
    driverName: 'Intel Graphics Software — Global 3D Settings',
    presets: {
      ultra_low: [
        { key: 'low_latency', label: 'Low latency mode', value: 'On + Boost', regKey: 'LowLatencyMode', regVal: 2 },
        { key: 'tex_quality', label: 'Texture filtering quality', value: 'Performance', regKey: 'TextureFilteringQuality', regVal: 2 },
        { key: 'vsync', label: 'Vertical sync', value: 'Always off', regKey: 'VerticalSync', regVal: 0 },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Off', regKey: 'AnisotropicFiltering', regVal: 0 },
        { key: 'tessellation', label: 'Adaptive tessellation', value: 'Off', regKey: 'AdaptiveTessellation', regVal: 0 },
        { key: 'power_save', label: 'Display power saving', value: 'Off', regKey: 'PowerConservation', regVal: 0 },
      ],
      low: [
        { key: 'low_latency', label: 'Low latency mode', value: 'On', regKey: 'LowLatencyMode', regVal: 1 },
        { key: 'tex_quality', label: 'Texture filtering quality', value: 'Balanced', regKey: 'TextureFilteringQuality', regVal: 1 },
        { key: 'vsync', label: 'Vertical sync', value: 'Application choice', regKey: 'VerticalSync', regVal: 1 },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Application choice', regKey: 'AnisotropicFiltering', regVal: 0 },
        { key: 'tessellation', label: 'Adaptive tessellation', value: 'On', regKey: 'AdaptiveTessellation', regVal: 1 },
        { key: 'power_save', label: 'Display power saving', value: 'Off', regKey: 'PowerConservation', regVal: 0 },
      ],
      stock: [
        { key: 'low_latency', label: 'Low latency mode', value: 'Driver default (Off)', regKey: 'LowLatencyMode', regVal: 0 },
        { key: 'tex_quality', label: 'Texture filtering quality', value: 'Balanced (default)', regKey: 'TextureFilteringQuality', regVal: 1 },
        { key: 'vsync', label: 'Vertical sync', value: 'Application choice', regKey: 'VerticalSync', regVal: 1 },
        { key: 'aniso', label: 'Anisotropic filtering', value: 'Application choice', regKey: 'AnisotropicFiltering', regVal: 0 },
        { key: 'tessellation', label: 'Adaptive tessellation', value: 'Driver default', regKey: 'AdaptiveTessellation', regVal: 1 },
        { key: 'power_save', label: 'Display power saving', value: 'Driver default', regKey: 'PowerConservation', regVal: 1 },
      ],
      native: [
        { key: 'low_latency', label: 'Low latency mode', value: 'On', regKey: 'LowLatencyMode', regVal: 1 },
        { key: 'tex_quality', label: 'Texture filtering quality', value: 'Quality', regKey: 'TextureFilteringQuality', regVal: 0 },
        { key: 'vsync', label: 'Vertical sync', value: 'Application choice', regKey: 'VerticalSync', regVal: 1 },
        { key: 'aniso', label: 'Anisotropic filtering', value: '16x', regKey: 'AnisotropicFiltering', regVal: 16 },
        { key: 'tessellation', label: 'Adaptive tessellation', value: 'Off', regKey: 'AdaptiveTessellation', regVal: 0 },
        { key: 'power_save', label: 'Display power saving', value: 'Off', regKey: 'PowerConservation', regVal: 0 },
      ],
    },
  },
};

// Engine-specific adaptations to Global 3D settings when a game benefits from different values
const GAME_OVERRIDES = {
  nvidia: {
    valorant: {
      ultra_low: {
        threaded: { value: 'On', dword: 1, reason: 'DX11 UE4 draw-call boost' },
      },
      low: {
        threaded: { value: 'On', dword: 1, reason: 'DX11 UE4 draw-call boost' },
      },
      native: {
        threaded: { value: 'On', dword: 1, reason: 'DX11 UE4 draw-call boost' },
      },
    },
    cs2: {
      ultra_low: {
        low_latency: { value: 'On', dword: 1, reason: 'Avoids Ultra vs. Source 2 Reflex conflict' },
        threaded: { value: 'On', dword: 1, reason: 'Source 2 frame-pacing boost' },
      },
      low: {
        threaded: { value: 'On', dword: 1, reason: 'Source 2 frame-pacing boost' },
      },
    },
    fortnite: {
      ultra_low: {
        low_latency: { value: 'On', dword: 1, reason: 'UE5 DX12 defers to in-game Reflex' },
        threaded: { value: 'Auto', dword: 0, reason: 'DX12 native multi-threading' },
      },
      low: {
        shader_cache: { value: 'Unlimited', dword: 0xffffffff, reason: 'Prevents UE5 shader stutters' },
      },
    },
    apex: {
      ultra_low: {
        low_latency: { value: 'On', dword: 1, reason: 'Smoother with Apex Reflex/DX12' },
        threaded: { value: 'On', dword: 1, reason: 'Source engine frame-time gain' },
      },
      low: {
        threaded: { value: 'On', dword: 1, reason: 'Source engine frame-time gain' },
      },
    },
    r6: {
      ultra_low: {
        threaded: { value: 'Auto', dword: 0, reason: 'AnvilNext DX12 threading' },
      },
      low: {
        neg_lod: { value: 'Clamp', dword: 1, reason: 'Sharp long-angle pixel sightlines' },
      },
    },
  },
  amd: {
    fortnite: {
      low: {
        shader_cache: { value: 'On', regVal: '2', reason: 'Prevents UE5 shader stutters' },
      },
    },
    cs2: {
      low: {
        tfq: { value: 'Performance', regVal: '2', reason: 'Higher Source 2 1% lows' },
      },
    },
    apex: {
      low: {
        tessellation: { value: 'Override off', regVal: '2', extraReg: { key: 'Tessellation', val: '0' }, reason: 'Reduces BR terrain overhead' },
      },
    },
  },
  intel: {
    fortnite: {
      ultra_low: {
        low_latency: { value: 'On', regVal: 1, reason: 'Smoother DX12 UE5 frame pacing' },
      },
    },
  },
};

function resolvePresetSettings(vendor, presetId, gameId = 'all') {
  const v = VENDOR_PRESETS[vendor] ? vendor : 'nvidia';
  const base = VENDOR_PRESETS[v].presets[presetId] || [];
  const gameOverrides = (GAME_OVERRIDES[v] && GAME_OVERRIDES[v][gameId] && GAME_OVERRIDES[v][gameId][presetId]) || {};
  const profile = getGameProfile(gameId);

  return base.map((item) => {
    const ov = gameOverrides[item.key];
    if (!ov) return { ...item, gameTuned: false, gameReason: '' };
    return {
      ...item,
      ...ov,
      gameTuned: true,
      gameReason: `${profile.shortName}: ${ov.reason}`,
    };
  });
}

function snapshotSettings(settings) {
  const map = {};
  for (const s of settings) map[s.key] = s.value;
  return map;
}

function classifyVendor(pnp, name) {
  const s = `${pnp || ''} ${name || ''}`.toUpperCase();
  if (s.includes('VEN_10DE') || s.includes('NVIDIA') || s.includes('GEFORCE') || s.includes('RTX') || s.includes('GTX')) return 'nvidia';
  if (s.includes('VEN_1002') || s.includes('AMD') || s.includes('RADEON')) return 'amd';
  if (s.includes('VEN_8086') || s.includes('INTEL')) return 'intel';
  return 'unknown';
}

async function detectGpuDriver() {
  const script = `
    $gpus = @(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue | Where-Object {
      $_.Name -notmatch 'Basic Display|Virtual|Remote|Indirect|Meta|Parsec'
    } | ForEach-Object {
      [PSCustomObject]@{
        name = $_.Name
        pnp = $_.PNPDeviceID
        driverVersion = $_.DriverVersion
        ramBytes = [double]$_.AdapterRAM
      }
    })
    $nvapi = Test-Path "$env:WINDIR\\System32\\nvapi64.dll"
    $hags = (Get-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers' -ErrorAction SilentlyContinue).HwSchMode
    [PSCustomObject]@{
      gpus = $gpus
      nvapiAvailable = [bool]$nvapi
      hagsEnabled = ($hags -eq 2)
    } | ConvertTo-Json -Depth 4 -Compress
  `;
  const raw = await runPSJson(script, { timeoutMs: 10000 });
  const list = Array.isArray(raw.gpus) ? raw.gpus : (raw.gpus ? [raw.gpus] : []);
  const enriched = list.map((g) => ({
    ...g,
    vendor: classifyVendor(g.pnp, g.name),
  }));

  const primary =
    enriched.find((g) => g.vendor === 'nvidia') ||
    enriched.find((g) => g.vendor === 'amd' && !/Radeon\(TM\)\s*Graphics$/i.test(g.name || '')) ||
    enriched.find((g) => g.vendor === 'amd') ||
    enriched.find((g) => g.vendor === 'intel') ||
    enriched[0] ||
    { name: 'Unknown GPU', vendor: 'nvidia', driverVersion: 'Unknown', pnp: '' };

  const saved = readSavedState();

  return {
    primary,
    gpus: enriched,
    detectedVendor: primary.vendor === 'unknown' ? 'nvidia' : primary.vendor,
    nvapiAvailable: Boolean(raw.nvapiAvailable),
    hagsEnabled: Boolean(raw.hagsEnabled),
    savedState: saved,
  };
}

function getGpu3dCatalog(vendor = 'nvidia', gameId = 'all') {
  const v = VENDOR_PRESETS[vendor] ? vendor : 'nvidia';
  return {
    vendor: v,
    gameId,
    label: VENDOR_PRESETS[v].label,
    driverName: VENDOR_PRESETS[v].driverName,
    presets: PRESET_META.map((m) => {
      const resolved = resolvePresetSettings(v, m.id, gameId);
      return {
        ...m,
        gameAdjustedCount: resolved.filter((s) => s.gameTuned).length,
        settings: resolved.map(({ key, label, value, gameTuned, gameReason }) => ({
          key,
          label,
          value,
          gameTuned,
          gameReason,
        })),
      };
    }),
  };
}

/**
 * Always applies 3D settings to the Global Settings (Base Profile) in NVIDIA Control Panel,
 * AND clears any conflicting per-game Program Settings overrides for the selected game
 * so Global Settings actually take effect.
 */
function buildNvidiaGlobalDrsScript(presetId, settingsList, targetExes) {
  const pairs = [];
  for (const s of settingsList) {
    pairs.push({ id: s.id >>> 0, val: s.dword >>> 0 });
    if (s.extra) {
      pairs.push({ id: s.extra.id >>> 0, val: s.extra.dword >>> 0 });
    }
  }
  const pairsCs = pairs
    .map((p) => `new uint[] { 0x${p.id.toString(16).toUpperCase()}u, 0x${p.val.toString(16).toUpperCase()}u }`)
    .join(', ');
  const exesCs = (targetExes || [])
    .map((e) => `"${e.replace(/\\/g, '\\\\').replace(/"/g, '')}"`)
    .join(', ');
  const isStock = presetId === 'stock' ? 'true' : 'false';

  return `
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class BareFrameNvGlobalDrs {
  [DllImport("nvapi64.dll", EntryPoint = "nvapi_QueryInterface", CallingConvention = CallingConvention.Cdecl)]
  private static extern IntPtr QueryInterface(uint id);

  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_Init();
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_Unload();
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_CreateSession(out IntPtr session);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_DestroySession(IntPtr session);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_LoadSettings(IntPtr session);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_SaveSettings(IntPtr session);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_GetBaseProfile(IntPtr session, out IntPtr profile);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_FindApp(IntPtr session, [MarshalAs(UnmanagedType.LPWStr)] string appName, out IntPtr profile, [In, Out] byte[] appBuf);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_SetSetting(IntPtr session, IntPtr profile, [In] byte[] settingBuf);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)] private delegate int D_DeleteSetting(IntPtr session, IntPtr profile, uint settingId);

  private static T GetFn<T>(uint id) where T : class {
    IntPtr p = QueryInterface(id);
    if (p == IntPtr.Zero) throw new Exception("Missing NVAPI function 0x" + id.ToString("X"));
    return Marshal.GetDelegateForFunctionPointer(p, typeof(T)) as T;
  }

  public static string Apply() {
    var init = GetFn<D_Init>(0x0150E828);
    var unload = GetFn<D_Unload>(0xD22BDD7E);
    var create = GetFn<D_CreateSession>(0x0694D52E);
    var destroy = GetFn<D_DestroySession>(0xDAD9CFF8);
    var load = GetFn<D_LoadSettings>(0x375DBD6B);
    var save = GetFn<D_SaveSettings>(0xFCBC7E14);
    var getBase = GetFn<D_GetBaseProfile>(0xDA8466A0);
    var findApp = GetFn<D_FindApp>(0xEEE566B2);
    var setSetting = GetFn<D_SetSetting>(0x577DD202);
    var delSetting = GetFn<D_DeleteSetting>(0xE4A26362);

    int rc = init();
    if (rc != 0) throw new Exception("NVAPI Init failed (" + rc + ")");

    IntPtr sess = IntPtr.Zero;
    try {
      rc = create(out sess);
      if (rc != 0) throw new Exception("NVAPI CreateSession failed (" + rc + ")");
      rc = load(sess);
      if (rc != 0) throw new Exception("NVAPI LoadSettings failed (" + rc + ")");

      // 1. Always apply to NVIDIA Global Settings (Base Profile)
      IntPtr baseProf = IntPtr.Zero;
      rc = getBase(sess, out baseProf);
      if (rc != 0) throw new Exception("NVAPI GetBaseProfile failed (" + rc + ")");

      uint[][] pairs = new uint[][] { ${pairsCs} };
      bool isStock = ${isStock};
      int applied = 0;
      int clearedConflicts = 0;
      int structSize = 12320;
      uint structVer = (1u << 16) | (uint)structSize;

      foreach (uint[] pair in pairs) {
        uint sid = pair[0];
        uint val = pair[1];
        if (isStock) {
          int drc = delSetting(sess, baseProf, sid);
          if (drc == 0 || drc == -160) { applied++; continue; }
        }
        byte[] buf = new byte[structSize];
        BitConverter.GetBytes(structVer).CopyTo(buf, 0);
        BitConverter.GetBytes(sid).CopyTo(buf, 4100);
        BitConverter.GetBytes(0u).CopyTo(buf, 4104);
        BitConverter.GetBytes(val).CopyTo(buf, 8220);
        if (setSetting(sess, baseProf, buf) == 0) applied++;
      }

      // 2. Clear conflicting per-game Program Settings overrides so Global Settings take effect
      string[] targetExes = new string[] { ${exesCs} };
      foreach (string exe in targetExes) {
        byte[] appBuf = new byte[16400];
        BitConverter.GetBytes((1u << 16) | 12296u).CopyTo(appBuf, 0);
        IntPtr gameProf = IntPtr.Zero;
        if (findApp(sess, exe, out gameProf, appBuf) == 0 && gameProf != IntPtr.Zero && gameProf != baseProf) {
          foreach (uint[] pair in pairs) {
            if (delSetting(sess, gameProf, pair[0]) == 0) clearedConflicts++;
          }
        }
      }

      rc = save(sess);
      if (rc != 0) throw new Exception("NVAPI SaveSettings failed (" + rc + ")");
      return "NVIDIA Control Panel (Global Settings)|" + applied + "|" + clearedConflicts;
    } finally {
      if (sess != IntPtr.Zero) destroy(sess);
      unload();
    }
  }
}
'@
[BareFrameNvGlobalDrs]::Apply()
`;
}

function buildAmdUmdScript(settingsList) {
  const backupDir = BACKUP_ROOT.replace(/\\/g, '\\\\');
  const ops = [];
  for (const s of settingsList) {
    if (s.regType === 'RootDWord') {
      ops.push(`Set-ItemProperty -Path $rootPath -Name '${s.regKey}' -Type DWord -Value ${s.regVal} -ErrorAction SilentlyContinue; $applied++`);
    } else if (s.regType === 'HexByte') {
      const hex = `0x3${s.regVal}`;
      ops.push(`Set-ItemProperty -Path $umdPath -Name '${s.regKey}' -Type Binary -Value ([byte[]](${hex},0x00)) -ErrorAction SilentlyContinue; $applied++`);
    } else {
      ops.push(`Set-ItemProperty -Path $umdPath -Name '${s.regKey}' -Type String -Value '${s.regVal}' -ErrorAction SilentlyContinue; $applied++`);
      if (s.extraReg) {
        ops.push(`Set-ItemProperty -Path $umdPath -Name '${s.extraReg.key}' -Type String -Value '${s.extraReg.val}' -ErrorAction SilentlyContinue; $applied++`);
      }
    }
  }

  return `
    $classRoot = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}'
    $adapter = Get-ChildItem $classRoot -ErrorAction SilentlyContinue | Where-Object {
      $_.PSChildName -match '^\\d{4}$' -and ((Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).MatchingDeviceId -match 'ven_1002')
    } | Select-Object -First 1
    if (-not $adapter) { throw 'No active AMD Radeon display adapter found in Windows registry.' }

    $rootPath = $adapter.PSPath
    $umdPath = Join-Path $rootPath 'UMD'
    if (-not (Test-Path $umdPath)) { New-Item -Path $umdPath -Force | Out-Null }

    $ts = Get-Date -Format 'yyyyMMdd-HHmmss'
    $bkDir = Join-Path "${backupDir}" "amd-3d-$ts"
    New-Item -ItemType Directory -Path $bkDir -Force | Out-Null
    $regRaw = $umdPath -replace '^Microsoft\\.PowerShell\\.Core\\\\Registry::', ''
    & reg.exe export $regRaw (Join-Path $bkDir 'amd_umd.reg') /y 2>$null | Out-Null

    $applied = 0
    ${ops.join('\n    ')}
    Write-Output "AMD Adrenalin (Global Graphics)|$applied|0"
  `;
}

function buildIntel3dScript(settingsList) {
  const backupDir = BACKUP_ROOT.replace(/\\/g, '\\\\');
  const ops = settingsList.map(
    (s) => `Set-ItemProperty -Path $cfgPath -Name '${s.regKey}' -Type DWord -Value ${s.regVal} -ErrorAction SilentlyContinue; $applied++`
  );

  return `
    $classRoot = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}'
    $adapter = Get-ChildItem $classRoot -ErrorAction SilentlyContinue | Where-Object {
      $_.PSChildName -match '^\\d{4}$' -and ((Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue).MatchingDeviceId -match 'ven_8086')
    } | Select-Object -First 1
    if (-not $adapter) { throw 'No active Intel Graphics adapter found in Windows registry.' }

    $cfgPath = Join-Path $adapter.PSPath 'BareFrame3D'
    if (-not (Test-Path $cfgPath)) { New-Item -Path $cfgPath -Force | Out-Null }

    $ts = Get-Date -Format 'yyyyMMdd-HHmmss'
    $bkDir = Join-Path "${backupDir}" "intel-3d-$ts"
    New-Item -ItemType Directory -Path $bkDir -Force | Out-Null
    $regRaw = $adapter.PSPath -replace '^Microsoft\\.PowerShell\\.Core\\\\Registry::', ''
    & reg.exe export $regRaw (Join-Path $bkDir 'intel_adapter.reg') /y 2>$null | Out-Null

    $applied = 0
    ${ops.join('\n    ')}
    Write-Output "Intel Graphics (Global Settings)|$applied|0"
  `;
}

async function applyWindowsGpuPreference(profile, isStock) {
  const script = `
    $prefKey = 'HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences'
    if (-not (Test-Path $prefKey)) { New-Item -Path $prefKey -Force | Out-Null }
    $exes = @()
    if ('${profile.id}' -eq 'valorant' -or '${profile.id}' -eq 'all') {
      $p = 'C:\\Riot Games\\VALORANT\\live\\ShooterGame\\Binaries\\Win64\\VALORANT-Win64-Shipping.exe'
      if (Test-Path $p) { $exes += $p }
    }
    if ('${profile.id}' -eq 'fortnite' -or '${profile.id}' -eq 'all') {
      foreach ($r in @('C:\\Program Files\\Epic Games\\Fortnite', 'D:\\Epic Games\\Fortnite')) {
        $p = Join-Path $r 'FortniteGame\\Binaries\\Win64\\FortniteClient-Win64-Shipping.exe'
        if (Test-Path $p) { $exes += $p }
      }
    }
    $count = 0
    foreach ($e in $exes) {
      if ('${isStock ? '1' : '0'}' -eq '1') {
        Remove-ItemProperty -Path $prefKey -Name $e -ErrorAction SilentlyContinue
      } else {
        Set-ItemProperty -Path $prefKey -Name $e -Type String -Value 'GpuPreference=2;' -ErrorAction SilentlyContinue
      }
      $count++
    }
    Write-Output $count
  `;
  try {
    const res = await runPS(script, { timeoutMs: 8000 });
    return parseInt((res.stdout || '0').trim(), 10) || 0;
  } catch {
    return 0;
  }
}

async function applyGpu3dPreset({ vendor, presetId, gameId = 'valorant' }) {
  const v = VENDOR_PRESETS[vendor] ? vendor : 'nvidia';
  if (!VENDOR_PRESETS[v].presets[presetId]) throw new Error(`Unknown 3D preset: ${presetId}`);

  const profile = getGameProfile(gameId);
  const resolved = resolvePresetSettings(v, presetId, profile.id);
  const targetExes = profile.executables || [];

  let script;
  if (v === 'nvidia') {
    script = buildNvidiaGlobalDrsScript(presetId, resolved, targetExes);
  } else if (v === 'amd') {
    script = buildAmdUmdScript(resolved);
  } else {
    script = buildIntel3dScript(resolved);
  }

  const res = await runPS(script, { timeoutMs: 25000 });
  if (res.code !== 0) {
    throw new Error((res.stderr || res.stdout || 'Failed to apply 3D driver settings').trim().split(/\r?\n/)[0]);
  }

  const lastLine = (res.stdout || '').trim().split(/\r?\n/).pop() || '';
  const [targetLabel = VENDOR_PRESETS[v].driverName, appliedStr = '0', clearedStr = '0'] = lastLine.split('|');
  const applied = parseInt(appliedStr, 10) || resolved.length;
  const clearedConflicts = parseInt(clearedStr, 10) || 0;

  const gpuPrefCount = await applyWindowsGpuPreference(profile, presetId === 'stock');

  const saved = readSavedState();
  saved[v] = {
    presetId,
    gameId: profile.id,
    gameShortName: profile.shortName,
    targetLabel,
    snapshot: snapshotSettings(resolved),
    appliedAt: new Date().toISOString(),
  };
  writeSavedState(saved);

  return {
    ok: true,
    vendor: v,
    presetId,
    targetLabel,
    applied,
    clearedConflicts,
    gpuPrefCount,
    requiresRestart: v !== 'nvidia',
  };
}

module.exports = {
  detectGpuDriver,
  getGpu3dCatalog,
  applyGpu3dPreset,
  resolvePresetSettings,
};
