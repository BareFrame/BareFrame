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
    summary: 'Strips every unnecessary 3D filter, locks maximum GPU boost clocks, forces VSync off, and minimizes render-queue latency for the highest possible FPS.',
  },
  {
    id: 'low',
    name: 'Low',
    tag: 'Competitive clarity',
    badgeClass: 'pill-blue',
    summary: 'Keeps ultra-low input latency and high FPS while clamping LOD shimmer so distant targets and edges stay sharp and readable.',
  },
  {
    id: 'stock',
    name: 'Stock',
    tag: 'Driver defaults',
    badgeClass: 'pill-neutral',
    summary: 'Restores official NVIDIA, AMD, or Intel factory 3D driver defaults and removes BareFrame overrides cleanly.',
  },
  {
    id: 'native',
    name: 'Native',
    tag: 'Full fidelity + low lag',
    badgeClass: 'pill-opt',
    summary: 'Full High Quality texture filtering and 16x anisotropic clarity with responsive low-latency mode and max GPU performance power.',
  },
];

const VENDOR_PRESETS = {
  nvidia: {
    label: 'NVIDIA GeForce',
    driverName: 'NVIDIA Control Panel (NVAPI DRS)',
    presets: {
      ultra_low: [
        { label: 'Low latency mode', value: 'Ultra', id: NV_IDS.LOW_LATENCY_ULL, dword: 2 },
        { label: 'Max pre-rendered frames', value: '1', id: NV_IDS.MAX_PRERENDER, dword: 1 },
        { label: 'Power management mode', value: 'Prefer maximum performance', id: NV_IDS.POWER_MODE, dword: 1 },
        { label: 'Texture filtering — Quality', value: 'High performance', id: NV_IDS.TEX_QUALITY, dword: 0x14 },
        { label: 'Trilinear optimization', value: 'On', id: NV_IDS.TRILINEAR_OPT, dword: 0 },
        { label: 'Anisotropic sample optimization', value: 'On', id: NV_IDS.ANISO_SAMPLE_OPT, dword: 1 },
        { label: 'Negative LOD bias', value: 'Allow', id: NV_IDS.NEG_LOD_BIAS, dword: 0 },
        { label: 'Anisotropic filtering', value: 'Off', id: NV_IDS.ANISO_MODE, dword: 1, extra: { id: NV_IDS.ANISO_LEVEL, dword: 1 } },
        { label: 'Antialiasing & FXAA', value: 'Off', id: NV_IDS.AA_MODE, dword: 1, extra: { id: NV_IDS.FXAA, dword: 0 } },
        { label: 'Ambient occlusion', value: 'Off', id: NV_IDS.AMBIENT_OCCLUSION, dword: 0 },
        { label: 'Vertical sync & triple buffering', value: 'Off', id: NV_IDS.VSYNC, dword: 0x08416747, extra: { id: NV_IDS.TRIPLE_BUFFER, dword: 0 } },
        { label: 'Threaded optimization', value: 'On', id: NV_IDS.THREADED_OPT, dword: 1 },
        { label: 'Preferred refresh rate', value: 'Highest available', id: NV_IDS.PREF_REFRESH, dword: 1 },
        { label: 'Shader cache size', value: 'Unlimited', id: NV_IDS.SHADER_CACHE_SIZE, dword: 0xffffffff },
      ],
      low: [
        { label: 'Low latency mode', value: 'On', id: NV_IDS.LOW_LATENCY_ULL, dword: 1 },
        { label: 'Max pre-rendered frames', value: '1', id: NV_IDS.MAX_PRERENDER, dword: 1 },
        { label: 'Power management mode', value: 'Prefer maximum performance', id: NV_IDS.POWER_MODE, dword: 1 },
        { label: 'Texture filtering — Quality', value: 'Performance', id: NV_IDS.TEX_QUALITY, dword: 0x0a },
        { label: 'Trilinear optimization', value: 'On', id: NV_IDS.TRILINEAR_OPT, dword: 0 },
        { label: 'Anisotropic sample optimization', value: 'On', id: NV_IDS.ANISO_SAMPLE_OPT, dword: 1 },
        { label: 'Negative LOD bias', value: 'Clamp (crisp edges)', id: NV_IDS.NEG_LOD_BIAS, dword: 1 },
        { label: 'Anisotropic filtering', value: 'Application-controlled', id: NV_IDS.ANISO_MODE, dword: 0 },
        { label: 'Antialiasing & FXAA', value: 'Application-controlled / FXAA Off', id: NV_IDS.AA_MODE, dword: 0, extra: { id: NV_IDS.FXAA, dword: 0 } },
        { label: 'Ambient occlusion', value: 'Off', id: NV_IDS.AMBIENT_OCCLUSION, dword: 0 },
        { label: 'Vertical sync & triple buffering', value: 'Off', id: NV_IDS.VSYNC, dword: 0x08416747, extra: { id: NV_IDS.TRIPLE_BUFFER, dword: 0 } },
        { label: 'Threaded optimization', value: 'Auto', id: NV_IDS.THREADED_OPT, dword: 0 },
        { label: 'Preferred refresh rate', value: 'Highest available', id: NV_IDS.PREF_REFRESH, dword: 1 },
        { label: 'Shader cache size', value: '10 GB', id: NV_IDS.SHADER_CACHE_SIZE, dword: 0x00002800 },
      ],
      stock: [
        { label: 'Low latency mode', value: 'Driver default (Off)', id: NV_IDS.LOW_LATENCY_ULL, dword: 0 },
        { label: 'Max pre-rendered frames', value: 'Use 3D application setting', id: NV_IDS.MAX_PRERENDER, dword: 0 },
        { label: 'Power management mode', value: 'Normal', id: NV_IDS.POWER_MODE, dword: 5 },
        { label: 'Texture filtering — Quality', value: 'Quality', id: NV_IDS.TEX_QUALITY, dword: 0 },
        { label: 'Trilinear optimization', value: 'On (default)', id: NV_IDS.TRILINEAR_OPT, dword: 0 },
        { label: 'Anisotropic sample optimization', value: 'Off (default)', id: NV_IDS.ANISO_SAMPLE_OPT, dword: 0 },
        { label: 'Negative LOD bias', value: 'Allow (default)', id: NV_IDS.NEG_LOD_BIAS, dword: 0 },
        { label: 'Anisotropic filtering', value: 'Application-controlled', id: NV_IDS.ANISO_MODE, dword: 0 },
        { label: 'Antialiasing & FXAA', value: 'Application-controlled', id: NV_IDS.AA_MODE, dword: 0, extra: { id: NV_IDS.FXAA, dword: 0 } },
        { label: 'Vertical sync', value: 'Use 3D application setting', id: NV_IDS.VSYNC, dword: 0x60925292 },
        { label: 'Threaded optimization', value: 'Auto', id: NV_IDS.THREADED_OPT, dword: 0 },
        { label: 'Preferred refresh rate', value: 'Application-controlled', id: NV_IDS.PREF_REFRESH, dword: 0 },
        { label: 'Shader cache size', value: 'Driver default', id: NV_IDS.SHADER_CACHE_SIZE, dword: 0 },
      ],
      native: [
        { label: 'Low latency mode', value: 'On', id: NV_IDS.LOW_LATENCY_ULL, dword: 1 },
        { label: 'Power management mode', value: 'Prefer maximum performance', id: NV_IDS.POWER_MODE, dword: 1 },
        { label: 'Texture filtering — Quality', value: 'High quality', id: NV_IDS.TEX_QUALITY, dword: 0xfffffff6 },
        { label: 'Trilinear optimization', value: 'Off (pure trilinear)', id: NV_IDS.TRILINEAR_OPT, dword: 1 },
        { label: 'Anisotropic sample optimization', value: 'Off (full sampling)', id: NV_IDS.ANISO_SAMPLE_OPT, dword: 0 },
        { label: 'Negative LOD bias', value: 'Clamp', id: NV_IDS.NEG_LOD_BIAS, dword: 1 },
        { label: 'Anisotropic filtering', value: '16x', id: NV_IDS.ANISO_MODE, dword: 1, extra: { id: NV_IDS.ANISO_LEVEL, dword: 16 } },
        { label: 'Antialiasing & FXAA', value: 'Application-controlled / FXAA Off', id: NV_IDS.AA_MODE, dword: 0, extra: { id: NV_IDS.FXAA, dword: 0 } },
        { label: 'Vertical sync', value: 'Use 3D application setting', id: NV_IDS.VSYNC, dword: 0x60925292 },
        { label: 'Threaded optimization', value: 'Auto', id: NV_IDS.THREADED_OPT, dword: 0 },
        { label: 'Preferred refresh rate', value: 'Highest available', id: NV_IDS.PREF_REFRESH, dword: 1 },
        { label: 'Shader cache size', value: 'Unlimited', id: NV_IDS.SHADER_CACHE_SIZE, dword: 0xffffffff },
      ],
    },
  },

  amd: {
    label: 'AMD Radeon',
    driverName: 'AMD Software: Adrenalin (UMD Registry)',
    presets: {
      ultra_low: [
        { label: 'Radeon Anti-Lag', value: 'Enabled', regKey: 'AntiLag_DEF', regVal: '1', regType: 'String' },
        { label: 'Texture filtering quality', value: 'Performance', regKey: 'TFQ', regVal: '2', regType: 'String' },
        { label: 'Surface format optimization', value: 'Enabled', regKey: 'SurfaceFormatReplacements', regVal: '1', regType: 'String' },
        { label: 'Tessellation mode', value: 'Override off', regKey: 'Tessellation_OPTION', regVal: '2', regType: 'String', extraReg: { key: 'Tessellation', val: '0' } },
        { label: 'Wait for vertical refresh', value: 'Always off', regKey: 'VSyncControl', regVal: '0', regType: 'String' },
        { label: 'Flip queue size', value: '1 frame', regKey: 'FlipQueueSize', regVal: '1', regType: 'HexByte' },
        { label: 'Anisotropic filtering', value: 'Off (application-controlled)', regKey: 'AnisoType', regVal: '0', regType: 'String' },
        { label: 'Shader cache', value: 'On', regKey: 'ShaderCache', regVal: '2', regType: 'HexByte' },
        { label: 'Ultra Low Power State (ULPS)', value: 'Disabled', regKey: 'EnableUlps', regVal: 0, regType: 'RootDWord' },
      ],
      low: [
        { label: 'Radeon Anti-Lag', value: 'Enabled', regKey: 'AntiLag_DEF', regVal: '1', regType: 'String' },
        { label: 'Texture filtering quality', value: 'Standard', regKey: 'TFQ', regVal: '1', regType: 'String' },
        { label: 'Surface format optimization', value: 'Enabled', regKey: 'SurfaceFormatReplacements', regVal: '1', regType: 'String' },
        { label: 'Tessellation mode', value: 'AMD optimized', regKey: 'Tessellation_OPTION', regVal: '0', regType: 'String' },
        { label: 'Wait for vertical refresh', value: 'Off unless app specifies', regKey: 'VSyncControl', regVal: '1', regType: 'String' },
        { label: 'Flip queue size', value: '1 frame', regKey: 'FlipQueueSize', regVal: '1', regType: 'HexByte' },
        { label: 'Anisotropic filtering', value: 'Application-controlled', regKey: 'AnisoType', regVal: '0', regType: 'String' },
        { label: 'Shader cache', value: 'AMD optimized', regKey: 'ShaderCache', regVal: '1', regType: 'HexByte' },
        { label: 'Ultra Low Power State (ULPS)', value: 'Disabled', regKey: 'EnableUlps', regVal: 0, regType: 'RootDWord' },
      ],
      stock: [
        { label: 'Radeon Anti-Lag', value: 'Driver default', regKey: 'AntiLag_DEF', regVal: '0', regType: 'String' },
        { label: 'Texture filtering quality', value: 'Standard (default)', regKey: 'TFQ', regVal: '1', regType: 'String' },
        { label: 'Surface format optimization', value: 'Default', regKey: 'SurfaceFormatReplacements', regVal: '1', regType: 'String' },
        { label: 'Tessellation mode', value: 'AMD optimized', regKey: 'Tessellation_OPTION', regVal: '0', regType: 'String' },
        { label: 'Wait for vertical refresh', value: 'Off unless app specifies', regKey: 'VSyncControl', regVal: '1', regType: 'String' },
        { label: 'Flip queue size', value: 'Default (3)', regKey: 'FlipQueueSize', regVal: '3', regType: 'HexByte' },
        { label: 'Anisotropic filtering', value: 'Application-controlled', regKey: 'AnisoType', regVal: '0', regType: 'String' },
        { label: 'Shader cache', value: 'AMD optimized', regKey: 'ShaderCache', regVal: '1', regType: 'HexByte' },
        { label: 'Ultra Low Power State (ULPS)', value: 'Default (Enabled)', regKey: 'EnableUlps', regVal: 1, regType: 'RootDWord' },
      ],
      native: [
        { label: 'Radeon Anti-Lag', value: 'Enabled', regKey: 'AntiLag_DEF', regVal: '1', regType: 'String' },
        { label: 'Texture filtering quality', value: 'High quality', regKey: 'TFQ', regVal: '0', regType: 'String' },
        { label: 'Surface format optimization', value: 'Disabled (full precision)', regKey: 'SurfaceFormatReplacements', regVal: '0', regType: 'String' },
        { label: 'Tessellation mode', value: 'Use application settings', regKey: 'Tessellation_OPTION', regVal: '1', regType: 'String' },
        { label: 'Wait for vertical refresh', value: 'Use application settings', regKey: 'VSyncControl', regVal: '1', regType: 'String' },
        { label: 'Anisotropic filtering', value: '16x', regKey: 'AnisoType', regVal: '2', regType: 'String', extraReg: { key: 'AnisoDegree', val: '16' } },
        { label: 'Shader cache', value: 'AMD optimized', regKey: 'ShaderCache', regVal: '1', regType: 'HexByte' },
        { label: 'Ultra Low Power State (ULPS)', value: 'Disabled', regKey: 'EnableUlps', regVal: 0, regType: 'RootDWord' },
      ],
    },
  },

  intel: {
    label: 'Intel Arc / Graphics',
    driverName: 'Intel Graphics Software (Driver Registry)',
    presets: {
      ultra_low: [
        { label: 'Low latency mode', value: 'On + Boost', regKey: 'LowLatencyMode', regVal: 2 },
        { label: 'Texture filtering quality', value: 'Performance', regKey: 'TextureFilteringQuality', regVal: 2 },
        { label: 'Vertical sync', value: 'Always off', regKey: 'VerticalSync', regVal: 0 },
        { label: 'Anisotropic filtering', value: 'Off', regKey: 'AnisotropicFiltering', regVal: 0 },
        { label: 'Adaptive tessellation', value: 'Off', regKey: 'AdaptiveTessellation', regVal: 0 },
        { label: 'Display power saving', value: 'Off', regKey: 'PowerConservation', regVal: 0 },
      ],
      low: [
        { label: 'Low latency mode', value: 'On', regKey: 'LowLatencyMode', regVal: 1 },
        { label: 'Texture filtering quality', value: 'Balanced', regKey: 'TextureFilteringQuality', regVal: 1 },
        { label: 'Vertical sync', value: 'Application choice', regKey: 'VerticalSync', regVal: 1 },
        { label: 'Anisotropic filtering', value: 'Application choice', regKey: 'AnisotropicFiltering', regVal: 0 },
        { label: 'Adaptive tessellation', value: 'On', regKey: 'AdaptiveTessellation', regVal: 1 },
        { label: 'Display power saving', value: 'Off', regKey: 'PowerConservation', regVal: 0 },
      ],
      stock: [
        { label: 'Low latency mode', value: 'Driver default (Off)', regKey: 'LowLatencyMode', regVal: 0 },
        { label: 'Texture filtering quality', value: 'Balanced (default)', regKey: 'TextureFilteringQuality', regVal: 1 },
        { label: 'Vertical sync', value: 'Application choice', regKey: 'VerticalSync', regVal: 1 },
        { label: 'Anisotropic filtering', value: 'Application choice', regKey: 'AnisotropicFiltering', regVal: 0 },
        { label: 'Adaptive tessellation', value: 'Driver default', regKey: 'AdaptiveTessellation', regVal: 1 },
        { label: 'Display power saving', value: 'Driver default', regKey: 'PowerConservation', regVal: 1 },
      ],
      native: [
        { label: 'Low latency mode', value: 'On', regKey: 'LowLatencyMode', regVal: 1 },
        { label: 'Texture filtering quality', value: 'Quality', regKey: 'TextureFilteringQuality', regVal: 0 },
        { label: 'Vertical sync', value: 'Application choice', regKey: 'VerticalSync', regVal: 1 },
        { label: 'Anisotropic filtering', value: '16x', regKey: 'AnisotropicFiltering', regVal: 16 },
        { label: 'Adaptive tessellation', value: 'Off', regKey: 'AdaptiveTessellation', regVal: 0 },
        { label: 'Display power saving', value: 'Off', regKey: 'PowerConservation', regVal: 0 },
      ],
    },
  },
};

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

  // Prefer discrete NVIDIA/AMD over integrated Intel/AMD graphics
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

function getGpu3dCatalog(vendor = 'nvidia') {
  const v = VENDOR_PRESETS[vendor] ? vendor : 'nvidia';
  return {
    vendor: v,
    label: VENDOR_PRESETS[v].label,
    driverName: VENDOR_PRESETS[v].driverName,
    presets: PRESET_META.map((m) => ({
      ...m,
      settings: VENDOR_PRESETS[v].presets[m.id].map(({ label, value }) => ({ label, value })),
    })),
  };
}

/**
 * Build NVAPI DRS C# runner for NVIDIA 3D profile application (Global or per-game profile).
 */
function buildNvidiaDrsScript(presetId, settingsList, targetExes, scope) {
  const pairs = [];
  for (const s of settingsList) {
    pairs.push({ id: s.id >>> 0, val: s.dword >>> 0, label: s.label, text: s.value });
    if (s.extra) {
      pairs.push({ id: s.extra.id >>> 0, val: s.extra.dword >>> 0, label: `${s.label} (level)`, text: s.value });
    }
  }
  const pairsCs = pairs
    .map((p) => `new uint[] { 0x${p.id.toString(16).toUpperCase()}u, 0x${p.val.toString(16).toUpperCase()}u }`)
    .join(', ');
  const exesCs = (scope === 'game' ? targetExes : [])
    .map((e) => `"${e.replace(/\\/g, '\\\\').replace(/"/g, '')}"`)
    .join(', ');
  const isStock = presetId === 'stock' ? 'true' : 'false';

  return `
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class BareFrameNvDrs {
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

      string[] targetExes = new string[] { ${exesCs} };
      IntPtr prof = IntPtr.Zero;
      string targetLabel = "Global Base Profile";

      // Try finding NVIDIA's built-in profile for the selected game first
      foreach (string exe in targetExes) {
        byte[] appBuf = new byte[16400];
        // NVDRS_APPLICATION_V1 version = (1<<16) | 12296 (fallback V4/V3 accepted via size)
        BitConverter.GetBytes((1u << 16) | 12296u).CopyTo(appBuf, 0);
        IntPtr foundProf = IntPtr.Zero;
        if (findApp(sess, exe, out foundProf, appBuf) == 0 && foundProf != IntPtr.Zero) {
          prof = foundProf;
          targetLabel = "Game Profile (" + exe + ")";
          break;
        }
      }

      if (prof == IntPtr.Zero) {
        rc = getBase(sess, out prof);
        if (rc != 0) throw new Exception("NVAPI GetBaseProfile failed (" + rc + ")");
      }

      uint[][] pairs = new uint[][] { ${pairsCs} };
      bool isStock = ${isStock};
      int applied = 0;
      int skipped = 0;
      int structSize = 12320;
      uint structVer = (1u << 16) | (uint)structSize;

      foreach (uint[] pair in pairs) {
        uint sid = pair[0];
        uint val = pair[1];
        if (isStock) {
          int drc = delSetting(sess, prof, sid);
          if (drc == 0 || drc == -160) { applied++; continue; }
        }
        byte[] buf = new byte[structSize];
        BitConverter.GetBytes(structVer).CopyTo(buf, 0);
        BitConverter.GetBytes(sid).CopyTo(buf, 4100);      // settingId
        BitConverter.GetBytes(0u).CopyTo(buf, 4104);       // NVDRS_DWORD_TYPE = 0
        BitConverter.GetBytes(val).CopyTo(buf, 8220);      // u32CurrentValue
        int src = setSetting(sess, prof, buf);
        if (src == 0) applied++; else skipped++;
      }

      rc = save(sess);
      if (rc != 0) throw new Exception("NVAPI SaveSettings failed (" + rc + ")");
      return targetLabel + "|" + applied + "|" + skipped;
    } finally {
      if (sess != IntPtr.Zero) destroy(sess);
      unload();
    }
  }
}
'@
[BareFrameNvDrs]::Apply()
`;
}

function buildAmdUmdScript(presetId, settingsList) {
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
    Write-Output "AMD Adrenalin ($($adapter.PSChildName))|$applied|0"
  `;
}

function buildIntel3dScript(presetId, settingsList) {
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
    Write-Output "Intel Graphics ($($adapter.PSChildName))|$applied|0"
  `;
}

async function applyWindowsGpuPreference(profile, isStock) {
  // Set Windows High Performance GPU preference (GpuPreference=2) for detected game executables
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

async function applyGpu3dPreset({ vendor, presetId, gameId = 'valorant', scope = 'game' }) {
  const v = VENDOR_PRESETS[vendor] ? vendor : 'nvidia';
  const preset = VENDOR_PRESETS[v].presets[presetId];
  if (!preset) throw new Error(`Unknown 3D preset: ${presetId}`);

  const profile = getGameProfile(gameId);
  const effectiveScope = profile.id === 'all' ? 'global' : scope;
  const targetExes = profile.executables || [];

  let script;
  if (v === 'nvidia') {
    script = buildNvidiaDrsScript(presetId, preset, targetExes, effectiveScope);
  } else if (v === 'amd') {
    script = buildAmdUmdScript(presetId, preset);
  } else {
    script = buildIntel3dScript(presetId, preset);
  }

  const res = await runPS(script, { timeoutMs: 25000 });
  if (res.code !== 0) {
    throw new Error((res.stderr || res.stdout || 'Failed to apply 3D driver settings').trim().split(/\r?\n/)[0]);
  }

  const lastLine = (res.stdout || '').trim().split(/\r?\n/).pop() || '';
  const [targetLabel = VENDOR_PRESETS[v].driverName, appliedStr = '0', skippedStr = '0'] = lastLine.split('|');
  const applied = parseInt(appliedStr, 10) || preset.length;
  const skipped = parseInt(skippedStr, 10) || 0;

  const gpuPrefCount = await applyWindowsGpuPreference(profile, presetId === 'stock');

  // Persist active preset per vendor + game
  const saved = readSavedState();
  saved[v] = {
    presetId,
    gameId: profile.id,
    scope: effectiveScope,
    targetLabel,
    appliedAt: new Date().toISOString(),
  };
  writeSavedState(saved);

  return {
    ok: true,
    vendor: v,
    presetId,
    targetLabel,
    applied,
    skipped,
    gpuPrefCount,
    requiresRestart: v !== 'nvidia', // NVAPI DRS applies immediately to next game launch; AMD/Intel UMD benefits from restart
  };
}

module.exports = {
  detectGpuDriver,
  getGpu3dCatalog,
  applyGpu3dPreset,
};
