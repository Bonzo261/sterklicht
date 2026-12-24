// Meting voor de systeemeisen (zie docs/systeemeisen.md).
//
// Gebruik (Linux, met Playwright en de release-build van `sterklicht`):
//   MEETSHOW_DIR=/tmp/meet cargo test --release -p sterklicht meetshows -- --ignored
//   node tools/meten.js <show: 1|2|4|8|16|demo|pixels> <tab: play|prog|stage|3d|-> [seconden]
// Met tab "-" draait alleen Sterklicht, zonder scherm.
//
// Start Sterklicht met de meetshow, drukt GO (cue 1: alles aan met effecten)
// en meet daarna het processorgebruik (100% = één kern) en het geheugen van
// Sterklicht en van de browser met de bedienpagina.
const { chromium } = require('playwright');
const { spawn, execSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const N = process.argv[2];
const universes = N === 'pixels' ? 16 : N === 'demo' ? 3 : +N;
const view = process.argv[3] || 'play';
const tab = view === '3d' ? 'stage' : view;
const secs = +(process.argv[4] || 20);
const ui = tab !== '-';
const shows = process.env.MEETSHOW_DIR || '/tmp/meet';
const bin = process.env.STERKLICHT || path.join(__dirname, '../target/release/sterklicht');
const port = 8090;

const cfg = fs.mkdtempSync('/tmp/sterklicht-meten-');
fs.mkdirSync(`${cfg}/Sterklicht`);
fs.copyFileSync(`${shows}/meetshow-${N}.json`, `${cfg}/Sterklicht/show.json`);

const stat = (pid) => fs.readFileSync(`/proc/${pid}/stat`, 'utf8').split(') ')[1].split(' ');
const cpu = (pid) => { const f = stat(pid); return (+f[11] + +f[12]) / 100; };
const kb = (pid, key) => +new RegExp(key + ':\\s+(\\d+)').exec(fs.readFileSync(`/proc/${pid}/status`, 'utf8'))[1];
const kids = (root) => {
  try {
    return execSync(`pgrep -P ${root}`).toString().trim().split('\n').filter(Boolean).flatMap((p) => [+p, ...kids(+p)]);
  } catch { return []; }
};
const sum = (pids, f) => pids.reduce((a, p) => { try { return a + f(p); } catch { return a; } }, 0);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  const srv = spawn(bin, ['--no-browser', '--no-bcf2000', '--universes', String(universes), '--artnet', '127.0.0.1', '--port', String(port)],
    { env: { ...process.env, XDG_CONFIG_HOME: cfg, HOME: cfg, RUST_LOG: 'warn' }, stdio: 'ignore' });
  const browserPids = () => kids(process.pid).filter((p) => p !== srv.pid);
  let browser, page;
  try {
    await wait(2500);
    if (ui) {
      browser = await chromium.launch({ headless: true });
      page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
      // Live licht: KWALITEIT=laag|normaal|hoog, LIVELICHT_GL=0 om zonder WebGL te tekenen.
      await page.addInitScript(([q, gl]) => {
        if (q) localStorage.setItem('sterklicht-livelicht-kwaliteit', q);
        if (gl) localStorage.setItem('sterklicht-livelicht-gl', gl);
      }, [process.env.KWALITEIT || '', process.env.LIVELICHT_GL || '']);
      await page.goto(`http://127.0.0.1:${port}/`);
      await wait(2000);
      await page.keyboard.press('Escape');
      await page.click('[data-mode="play"]', { timeout: 5000 });
      await page.click('[data-tab="play"]', { timeout: 5000 });
      await page.keyboard.press('Space');
      await wait(500);
      if (tab === 'prog') await page.click('[data-mode="prog"]', { timeout: 5000 });
      if (tab !== 'play') await page.click(`[data-tab="${tab}"]`, { timeout: 5000 });
      if (view === '3d') await page.click('#st-3d', { timeout: 5000 });
      if (view === 'stage' && process.env.LIVE !== '0') await page.click('#st-live', { timeout: 5000 });
      if (process.env.SCREENSHOT) { await wait(1500); await page.screenshot({ path: process.env.SCREENSHOT }); }
    } else {
      const ws = new WebSocket(`ws://127.0.0.1:${port}/ws`);
      await new Promise((r) => (ws.onopen = r));
      ws.send(JSON.stringify({ type: 'show', cmd: { op: 'go' } }));
    }
    await wait(3000); // de fade van cue 1
    const s0 = cpu(srv.pid), b0 = sum(browserPids(), cpu), t0 = Date.now();
    await wait(secs * 1000);
    const dt = (Date.now() - t0) / 1000;
    const out = {
      show: N, tab: view,
      sterklicht_cpu: +((cpu(srv.pid) - s0) / dt * 100).toFixed(1),
      sterklicht_mb: Math.round(kb(srv.pid, 'VmHWM') / 1024),
      browser_cpu: ui ? +((sum(browserPids(), cpu) - b0) / dt * 100).toFixed(1) : 0,
      browser_mb: ui ? Math.round(sum(browserPids(), (p) => kb(p, 'VmRSS')) / 1024) : 0,
    };
    if (view === '3d') {
      out.beelden_per_s = +(await page.evaluate(async () => { const f = view3d.frames; await new Promise((r) => setTimeout(r, 3000)); return (view3d.frames - f) / 3; })).toFixed(1);
    }
    if (view === 'stage') {
      out.tekent = await page.evaluate(() => liveLight.engine());
      out.beelden_per_s = +(await page.evaluate(async () => { const f = liveLight.frames; await new Promise((r) => setTimeout(r, 3000)); return (liveLight.frames - f) / 3; })).toFixed(1);
    }
    if (ui) {
      out.fps = await page.evaluate(() => new Promise((r) => {
        let n = 0; const t = performance.now();
        const f = () => { n++; if (performance.now() - t < 2000) requestAnimationFrame(f); else r(n / 2); };
        requestAnimationFrame(f);
      }));
    }
    console.log(JSON.stringify(out));
  } finally {
    if (browser) await browser.close();
    srv.kill();
    fs.rmSync(cfg, { recursive: true, force: true });
  }
})();
