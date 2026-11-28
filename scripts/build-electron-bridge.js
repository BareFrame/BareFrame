/**
 * Builds a tiny (~4 KB) Electron-to-Rust migration bridge (`BareFrame-Patch.zip` + `patch-manifest.json`)
 * exclusively so existing Electron v0.1.6–v0.1.18 users clicking "Install patch" upgrade seamlessly
 * to the ~4 MB Native Rust v0.2.0 binary (bypassing v0.1.18's legacy 10 MB full-installer size guard)
 * and automatically reclaim ~285 MB of old Electron runtime files.
 *
 * Native Rust v0.2.0+ clients ignore BareFrame-Patch.zip and update directly via BareFrame-Setup.exe.
 */
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const crypto = require('crypto');

const ROOT = path.resolve(__dirname, '..');
const DIST = path.join(ROOT, 'dist');
const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
const VERSION = String(pkg.version || '0.2.0');

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let k = 0; k < 8; k++) c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1);
    table[i] = c >>> 0;
  }
  return table;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function createZip(entries) {
  const localChunks = [];
  const centralChunks = [];
  let offset = 0;

  for (const entry of entries) {
    const cleanName = String(entry.name).replace(/\\/g, '/');
    const nameBuf = Buffer.from(cleanName, 'utf8');
    const rawBuf = Buffer.isBuffer(entry.data) ? entry.data : Buffer.from(entry.data, 'utf8');
    const deflated = zlib.deflateRawSync(rawBuf, { level: 9 });
    const useDeflate = deflated.length < rawBuf.length;
    const payload = useDeflate ? deflated : rawBuf;
    const method = useDeflate ? 8 : 0;
    const crc = crc32(rawBuf);

    const lfh = Buffer.alloc(30);
    lfh.writeUInt32LE(0x04034b50, 0);
    lfh.writeUInt16LE(20, 4);
    lfh.writeUInt16LE(0x0800, 6);
    lfh.writeUInt16LE(method, 8);
    lfh.writeUInt16LE(0, 10);
    lfh.writeUInt16LE(0x5421, 12);
    lfh.writeUInt32LE(crc, 14);
    lfh.writeUInt32LE(payload.length, 18);
    lfh.writeUInt32LE(rawBuf.length, 22);
    lfh.writeUInt16LE(nameBuf.length, 26);
    lfh.writeUInt16LE(0, 28);
    localChunks.push(lfh, nameBuf, payload);

    const cdh = Buffer.alloc(46);
    cdh.writeUInt32LE(0x02014b50, 0);
    cdh.writeUInt16LE(20, 4);
    cdh.writeUInt16LE(20, 6);
    cdh.writeUInt16LE(0x0800, 8);
    cdh.writeUInt16LE(method, 10);
    cdh.writeUInt16LE(0, 12);
    cdh.writeUInt16LE(0x5421, 14);
    cdh.writeUInt32LE(crc, 16);
    cdh.writeUInt32LE(payload.length, 20);
    cdh.writeUInt32LE(rawBuf.length, 24);
    cdh.writeUInt16LE(nameBuf.length, 28);
    cdh.writeUInt32LE(offset, 42);
    centralChunks.push(cdh, nameBuf);

    offset += lfh.length + nameBuf.length + payload.length;
  }

  const centralBuf = Buffer.concat(centralChunks);
  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(centralBuf.length, 12);
  eocd.writeUInt32LE(offset, 16);
  return Buffer.concat([...localChunks, centralBuf, eocd]);
}

const MIGRATOR_MAIN_JS = `
const { app, BrowserWindow } = require('electron');
const https = require('https');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

const TARGET_VER = '${VERSION}';
const patchRoot = process.env.BAREFRAME_PATCH_ROOT || path.join(process.env.LOCALAPPDATA || os.homedir(), 'BareFrame');
try { fs.unlinkSync(path.join(patchRoot, 'active-patch.json')); } catch {}

function downloadRustBinary(url, dest, onPct, redirects = 6) {
  return new Promise((resolve, reject) => {
    https.get(url, { headers: { 'User-Agent': 'BareFrame-Rust-Migrator/' + TARGET_VER } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        if (redirects <= 0) return reject(new Error('Too many redirects'));
        return resolve(downloadRustBinary(res.headers.location, dest, onPct, redirects - 1));
      }
      if (res.statusCode !== 200) {
        res.resume();
        return reject(new Error('HTTP ' + res.statusCode));
      }
      const total = parseInt(res.headers['content-length'] || '0', 10);
      let received = 0;
      const out = fs.createWriteStream(dest);
      res.on('data', (c) => {
        received += c.length;
        if (total > 0) onPct(Math.min(99, Math.round((received / total) * 100)));
      });
      res.pipe(out);
      out.on('finish', () => out.close(() => {
        if (received < 1048576) return reject(new Error('Incomplete download'));
        resolve(dest);
      }));
      out.on('error', reject);
    }).on('error', reject);
  });
}

app.whenReady().then(async () => {
  const win = new BrowserWindow({
    width: 460,
    height: 195,
    frame: false,
    resizable: false,
    backgroundColor: '#1B2330',
    webPreferences: { contextIsolation: true, nodeIntegration: false }
  });
  await win.loadFile(path.join(__dirname, 'renderer', 'index.html'));

  const setStatus = (txt, pct) => {
    if (!win.isDestroyed()) {
      win.webContents.executeJavaScript(
        'document.getElementById("st").textContent=' + JSON.stringify(txt) + ';' +
        'document.getElementById("bar").style.width="' + pct + '%";'
      ).catch(() => {});
    }
  };

  try {
    const isPortable = Boolean(process.env.PORTABLE_EXECUTABLE_FILE);
    const asset = isPortable ? 'BareFrame-Portable.exe' : 'BareFrame-Setup.exe';
    const url = 'https://github.com/BareFrame/BareFrame/releases/download/v' + TARGET_VER + '/' + asset;
    const dlPath = path.join(os.tmpdir(), 'BareFrame-Rust-' + TARGET_VER + '-' + asset);

    setStatus('Downloading Native Rust engine (v' + TARGET_VER + ')…', 8);
    await downloadRustBinary(url, dlPath, (pct) => {
      setStatus('Downloading Native Rust engine… ' + pct + '%', pct);
    });
    setStatus('Installing Native Rust build & cleaning Electron files…', 100);

    const currentExe = process.env.PORTABLE_EXECUTABLE_FILE || process.execPath;
    const installDir = path.dirname(currentExe);
    const batPath = path.join(os.tmpdir(), 'bf-rust-migrate-' + Date.now() + '.cmd');

    let lines;
    if (isPortable) {
      lines = [
        '@echo off',
        'ping 127.0.0.1 -n 3 >nul',
        'taskkill /F /IM BareFrame.exe >nul 2>&1',
        'ping 127.0.0.1 -n 2 >nul',
        'rmdir /s /q "%LOCALAPPDATA%\\\\BareFrame\\\\patches" >nul 2>&1',
        'copy /Y "' + dlPath + '" "' + currentExe + '" >nul 2>&1',
        'del /f /q "' + dlPath + '" >nul 2>&1',
        'start "" "' + currentExe + '"',
        'del /f /q "%~f0" >nul 2>&1',
        ''
      ];
    } else {
      lines = [
        '@echo off',
        'ping 127.0.0.1 -n 3 >nul',
        'taskkill /F /IM BareFrame.exe >nul 2>&1',
        'ping 127.0.0.1 -n 2 >nul',
        'rmdir /s /q "%LOCALAPPDATA%\\\\BareFrame\\\\patches" >nul 2>&1',
        'rmdir /s /q "' + installDir + '\\\\resources" >nul 2>&1',
        'rmdir /s /q "' + installDir + '\\\\locales" >nul 2>&1',
        'del /f /q "' + installDir + '\\\\*.pak" "' + installDir + '\\\\*.bin" "' + installDir + '\\\\icudtl.dat" "' + installDir + '\\\\ffmpeg.dll" "' + installDir + '\\\\vk_swiftshader*" "' + installDir + '\\\\libEGL.dll" "' + installDir + '\\\\libGLESv2.dll" "' + installDir + '\\\\d3dcompiler_47.dll" >nul 2>&1',
        'start "" /wait "' + dlPath + '" /S /D=' + installDir,
        'ping 127.0.0.1 -n 2 >nul',
        'del /f /q "' + dlPath + '" >nul 2>&1',
        'if exist "' + currentExe + '" (',
        '  start "" "' + currentExe + '"',
        ') else if exist "%LOCALAPPDATA%\\\\BareFrame\\\\BareFrame.exe" (',
        '  start "" "%LOCALAPPDATA%\\\\BareFrame\\\\BareFrame.exe"',
        ') else if exist "%LOCALAPPDATA%\\\\Programs\\\\BareFrame\\\\BareFrame.exe" (',
        '  start "" "%LOCALAPPDATA%\\\\Programs\\\\BareFrame\\\\BareFrame.exe"',
        ')',
        'del /f /q "%~f0" >nul 2>&1',
        ''
      ];
    }

    fs.writeFileSync(batPath, lines.join('\\r\\n'), 'ascii');
    const child = spawn('cmd.exe', ['/c', 'start', '""', '/min', '"' + batPath + '"'], {
      detached: true,
      stdio: 'ignore',
      windowsVerbatimArguments: true,
    });
    child.unref();
    setTimeout(() => app.exit(0), 350);
  } catch (err) {
    setStatus('Upgrade error: ' + (err && err.message ? err.message : err) + ' — grab v' + TARGET_VER + ' at bareframe.github.io/BareFrame', 100);
    setTimeout(() => app.exit(1), 6000);
  }
});
`;

const MIGRATOR_HTML = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body {
    background: #1B2330; color: #F4F6FA;
    font-family: 'Segoe UI', system-ui, sans-serif;
    padding: 28px 30px; display: flex; flex-direction: column; justify-content: center; height: 100vh;
    border: 1px solid rgba(255,255,255,0.1);
  }
  .kicker { font-size: 11px; text-transform: uppercase; letter-spacing: 0.08em; color: #5C95EB; font-weight: 700; margin-bottom: 6px; }
  h1 { font-size: 17px; font-weight: 700; margin-bottom: 8px; }
  p { font-size: 12.5px; color: #9CA8BD; margin-bottom: 16px; }
  .rail { height: 7px; border-radius: 99px; background: #141B26; overflow: hidden; }
  .fill { height: 100%; width: 6%; background: linear-gradient(90deg, #1B56B8, #5C95EB); transition: width 0.18s ease; }
</style>
</head>
<body>
  <div class="kicker">BareFrame Native Rust Engine</div>
  <h1>Upgrading to BareFrame v${VERSION}</h1>
  <p id="st">Connecting to GitHub Releases…</p>
  <div class="rail"><div id="bar" class="fill"></div></div>
</body>
</html>
`;

const entries = [
  { name: 'package.json', data: JSON.stringify({ name: 'bareframe', version: VERSION }, null, 2) + '\n' },
  { name: 'src/app-main.js', data: MIGRATOR_MAIN_JS },
  { name: 'src/preload.js', data: '// Native Rust migration bridge\n' },
  { name: 'src/renderer/index.html', data: MIGRATOR_HTML },
  { name: 'src/renderer/app.js', data: '// Native Rust migration bridge\n' },
];

const zipBuf = createZip(entries);
const sha256 = crypto.createHash('sha256').update(zipBuf).digest('hex');

fs.mkdirSync(DIST, { recursive: true });
fs.writeFileSync(path.join(DIST, 'BareFrame-Patch.zip'), zipBuf);

const manifest = {
  version: VERSION,
  electronVersion: '35.0.0',
  electronMajor: 35,
  assetName: 'BareFrame-Patch.zip',
  sizeBytes: zipBuf.length,
  fileCount: entries.length,
  sha256,
};
fs.writeFileSync(path.join(DIST, 'patch-manifest.json'), JSON.stringify(manifest, null, 2) + '\n', 'utf8');

console.log(
  `Built Electron->Rust bridge BareFrame-Patch.zip v${VERSION} (${(zipBuf.length / 1024).toFixed(1)} KB, sha256=${sha256.slice(0, 12)}…)`
);
