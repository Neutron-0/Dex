// Deterministic Screenshot Capture for Dex Visual Quality Rounds
// Uses installed Microsoft Edge headless + Node 26 built-in WebSocket CDP.
// Usage: node scripts/capture-visual-reviews.mjs <round-dir-name> [port]

import { spawn } from 'node:child_process';
import { mkdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';

const roundName = process.argv[2] || 'round-1';
const port = Number(process.argv[3] || 5173);
const baseUrl = `http://localhost:${port}`;
const outDir = join('docs', 'design', 'visual-reviews', roundName);
mkdirSync(outDir, { recursive: true });

const EDGE_PATH = 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';
const CDP_PORT = 9229;
const userDataDir = join(process.env.TEMP || 'C:\\Windows\\Temp', `dex-cdp-${process.pid}`);

const edge = spawn(
  EDGE_PATH,
  [
    '--headless=new',
    `--remote-debugging-port=${CDP_PORT}`,
    `--user-data-dir=${userDataDir}`,
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    'about:blank',
  ],
  { stdio: 'ignore' }
);

async function waitForCdp() {
  for (let i = 0; i < 40; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`);
      if (res.ok) {
        const targets = await res.json();
        const page = targets.find((t) => t.type === 'page');
        if (page?.webSocketDebuggerUrl) return page.webSocketDebuggerUrl;
      }
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error('Timed out waiting for Edge CDP');
}

class CdpClient {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.seq = 1;
    this.pending = new Map();
  }
  async connect() {
    await new Promise((resolve, reject) => {
      this.ws.addEventListener('open', resolve, { once: true });
      this.ws.addEventListener('error', reject, { once: true });
    });
    this.ws.addEventListener('message', (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(msg.error.message));
        else resolve(msg.result);
      }
    });
  }
  send(method, params = {}) {
    const id = this.seq++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  async eval(expression) {
    const res = await this.send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    return res?.result?.value;
  }
  async setViewport(width, height) {
    await this.send('Emulation.setDeviceMetricsOverride', {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
  }
  async screenshot(filename) {
    const { data } = await this.send('Page.captureScreenshot', { format: 'png' });
    const fs = await import('node:fs');
    fs.writeFileSync(join(outDir, filename), Buffer.from(data, 'base64'));
  }
  close() {
    this.ws.close();
  }
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

try {
  const wsUrl = await waitForCdp();
  const cdp = new CdpClient(wsUrl);
  await cdp.connect();
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');
  await cdp.setViewport(1280, 720);

  // 1. Assistant Home Dark
  await cdp.send('Page.navigate', { url: `${baseUrl}/?window=main` });
  await sleep(1400);
  await cdp.eval(`(() => {
    const raw = localStorage.getItem('dex_ui_preferences_v1');
    const prefs = raw ? JSON.parse(raw) : {};
    prefs.themeMode = 'dark';
    prefs.sidebarCollapsed = false;
    localStorage.setItem('dex_ui_preferences_v1', JSON.stringify(prefs));
  })()`);
  await cdp.send('Page.reload');
  await sleep(2200);
  await cdp.screenshot('01-assistant-home-dark-1280x720.png');

  // 2. Submit a prompt and capture completed conversation
  await cdp.eval(`(() => {
    const ta = document.getElementById('dex-composer-input');
    const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set;
    setter.call(ta, 'Check my system health and explain what is running');
    ta.dispatchEvent(new Event('input', { bubbles: true }));
  })()`);
  await sleep(150);
  await cdp.eval(`document.querySelector('button[aria-label="Send message"]')?.click()`);
  await sleep(1000);
  await cdp.screenshot('03-conversation-completed-1280x720.png');

  // 3. Conversations, Automations, Memory, Voice, Activity, Settings
  const navTabs = [
    ['conversations', '04-conversations-1280x720.png'],
    ['automations', '05-automations-1280x720.png'],
    ['memory', '06-memory-1280x720.png'],
    ['voice', '07-voice-1280x720.png'],
    ['activity', '09-activity-1280x720.png'],
    ['settings', '10-settings-dark-1280x720.png'],
  ];
  for (const [tab, file] of navTabs) {
    await cdp.eval(`window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: '${tab}' }))`);
    await sleep(600);
    await cdp.screenshot(file);
  }

  // Use localStorage themeMode directly for Light screenshots so reload is 100% deterministic
  await cdp.eval(`(() => {
    const raw = localStorage.getItem('dex_ui_preferences_v1');
    const prefs = raw ? JSON.parse(raw) : {};
    prefs.themeMode = 'light';
    prefs.sidebarCollapsed = false;
    localStorage.setItem('dex_ui_preferences_v1', JSON.stringify(prefs));
  })()`);
  await cdp.send('Page.reload');
  await sleep(1600);
  await cdp.screenshot('12-assistant-home-light-1280x720.png');

  await cdp.eval(`window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: 'settings' }))`);
  await sleep(500);
  await cdp.eval(`Array.from(document.querySelectorAll('button')).find(b => b.textContent?.trim() === 'Appearance')?.click()`);
  await sleep(300);
  await cdp.screenshot('11-settings-light-1280x720.png');

  await cdp.eval(`Array.from(document.querySelectorAll('button')).find(b => b.textContent?.includes('Privacy'))?.click()`);
  await sleep(300);
  await cdp.screenshot('11b-settings-privacy-light-1280x720.png');

  // Switch back to Dark for narrow/wide checks
  await cdp.eval(`(() => {
    const raw = localStorage.getItem('dex_ui_preferences_v1');
    const prefs = raw ? JSON.parse(raw) : {};
    prefs.themeMode = 'dark';
    prefs.sidebarCollapsed = false;
    localStorage.setItem('dex_ui_preferences_v1', JSON.stringify(prefs));
  })()`);
  await cdp.send('Page.reload');
  await sleep(1400);
  await cdp.eval(`window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: 'settings' }))`);
  await sleep(500);

  // 6. Narrow 900x720 Settings & Assistant
  await cdp.setViewport(900, 720);
  await sleep(300);
  await cdp.screenshot('13-settings-narrow-900x720.png');

  await cdp.eval(`window.dispatchEvent(new CustomEvent('dex:navigate-tab', { detail: 'assistant' }))`);
  await sleep(300);
  await cdp.screenshot('14-assistant-narrow-900x720.png');

  // 7. 1440x900 & 1920x1080
  await cdp.setViewport(1440, 900);
  await sleep(250);
  await cdp.screenshot('15-assistant-1440x900.png');

  await cdp.setViewport(1920, 1080);
  await sleep(250);
  await cdp.screenshot('16-assistant-1920x1080.png');

  // 8. Command Palette at 1280x720
  await cdp.setViewport(1280, 720);
  await cdp.eval(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }))`);
  await sleep(300);
  await cdp.screenshot('17-command-palette-1280x720.png');

  // 9. Floating companion widget
  await cdp.send('Page.navigate', { url: `${baseUrl}/?window=widget` });
  await cdp.setViewport(280, 340);
  await sleep(700);
  await cdp.screenshot('18-floating-companion-widget.png');

  cdp.close();
  console.log(`Captured screenshots in ${outDir}`);
} finally {
  edge.kill();
  try {
    rmSync(userDataDir, { recursive: true, force: true });
  } catch {
    // ignore cleanup lock
  }
}
