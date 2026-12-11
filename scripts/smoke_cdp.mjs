// Dex live smoke test over CDP (WebView2 remote debugging).
//
// Prerequisite: launch the app with debugging enabled, e.g. PowerShell:
//   $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port=9222'
//   .\dex.exe
// Then:  node scripts/smoke_cdp.mjs
//
// Covers: settings/provider validation + inference, all 19 Cyber Cat clips
// via the pet animation picker, TTS engines, voice start/stop state,
// system/context/timeline/onboarding/skills commands, dictionary
// add/remove, settings save roundtrip, a real LLM execution, pet
// hide/show. Exits non-zero if any check fails. Hardware-dependent
// behaviour (audible speech, mic transcription quality) cannot be asserted
// here — see docs/VERIFICATION.md for the manual checklist.

const BASE = 'http://127.0.0.1:9222';
const results = [];
function check(name, ok, detail = '') {
  results.push({ name, ok: !!ok, detail: String(detail).slice(0, 160) });
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? ' — ' + String(detail).slice(0, 140) : ''}`);
}
const sleep = ms => new Promise(r => setTimeout(r, ms));

async function listPages() {
  const list = await (await fetch(`${BASE}/json/list`)).json();
  const pages = list.filter(t => t.type === 'page');
  const out = [];
  for (const p of pages) {
    const c = await connect(p.webSocketDebuggerUrl);
    await c.send('Runtime.enable', {});
    const size = await ev(c, `innerWidth + 'x' + innerHeight`).catch(() => '');
    out.push({ size, conn: c, url: p.url });
  }
  return out;
}
async function connectPage(wanted) {
  for (const pg of await listPages()) {
    if (pg.size === wanted) return pg.conn;
    pg.conn.ws.close();
  }
  throw new Error(`no page ${wanted} found`);
}
async function findPage(predicate, label) {
  for (const pg of await listPages()) {
    if (predicate(pg.size)) return pg.conn;
    pg.conn.ws.close();
  }
  throw new Error(`no ${label} page found`);
}
function connect(wsUrl) {
  return new Promise((res, rej) => {
    const ws = new WebSocket(wsUrl);
    let id = 0; const pending = new Map();
    ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
    ws.onerror = rej;
    ws.onopen = () => res({
      ws,
      send(m, p = {}) { return new Promise(r => { const i = ++id; pending.set(i, r); ws.send(JSON.stringify({ id: i, method: m, params: p })); }); },
    });
  });
}
async function ev(c, expr) {
  const r = await c.send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
  if (r.result?.exceptionDetails) throw new Error((r.result.exceptionDetails.exception?.description ?? 'eval failed').slice(0, 200));
  return r.result?.result?.value;
}
const inv = (cmd, argsExpr = '{}') => `window.__TAURI_INTERNALS__.invoke('${cmd}', ${argsExpr})`;

const widget = await connectPage('260x320');
// The dashboard is created lazily on first use (keeps idle memory low).
await ev(widget, `(async () => await ${inv('show_main_window')})()`);
let main = null;
for (let i = 0; i < 24 && !main; i++) {
  await sleep(500);
  try {
    main = await findPage((s) => {
      const [w, h] = (s || '0x0').split('x').map(Number);
      return w >= 900 && w <= 1400 && h >= 600 && h <= 940;
    }, 'dashboard');
  } catch { /* not created yet */ }
}
if (!main) throw new Error('dashboard window did not appear after show_main_window');
console.log('connected to widget + dashboard (lazily created)');

// ── Settings + provider ────────────────────────────────────────────────
let settings;
try {
  settings = await ev(widget, `(async () => await ${inv('get_app_settings')})()`);
  check('get_app_settings (migrated provider/model)', settings.provider && settings.model, `${settings.provider}/${settings.model}`);
  check('api key present, masked in DTO (value never leaves backend)', settings.has_api_key === true && (settings.api_key || '') === '', `has=${settings.has_api_key}`);
} catch (e) { check('get_app_settings', false, e.message); }

try {
  const v = await ev(widget, `(async () => { const s = window.__s || (window.__s = await ${inv('get_app_settings')}); return await ${inv('validate_provider', '{provider: s.provider, apiKey: s.api_key, baseUrl: s.base_url}')}; })()`);
  check('validate_provider authenticated', v.status === 'authenticated', `${v.status} ${v.latency_ms}ms models=${v.models?.length}`);
  check('discovered catalogue non-empty', (v.models?.length ?? 0) >= 5, v.models?.map(m => m.id).join(', '));
  const stt = v.models?.find(m => (m.capabilities ?? []).includes('speech_to_text'));
  check('STT model in catalogue with capability', !!stt, stt?.id);
} catch (e) { check('validate_provider', false, e.message); }

try {
  const s = settings;
  const t = await ev(widget, `(async () => { const st = window.__s; return await ${inv('test_model_connection', '{provider: st.provider, model: st.model, apiKey: st.api_key, baseUrl: st.base_url}')}; })()`);
  check('test_model_connection live inference', t.success, `${t.model ?? s.model} ${t.latency_ms}ms`);
} catch (e) { check('test_model_connection', false, e.message); }

// Settings save roundtrip (persona marker, restored after).
if (settings) {
  try {
    const marker = '__smoke_test__';
    await ev(widget, `(async () => { const s = await ${inv('get_app_settings')}; s.persona = '${marker}'; await ${inv('save_app_settings', '{settings: s}')}; return true; })()`);
    const after = await ev(widget, `(async () => await ${inv('get_app_settings')})()`);
    check('settings save roundtrip (DPAPI persist)', after.persona === marker);
    settings.persona = '';
    await ev(widget, `(async () => { await ${inv('save_app_settings', '{settings: undefined}')}; return true; })()`.replace('{settings: undefined}', `{settings: ${JSON.stringify({ ...after, persona: '' })}}`));
    const restored = await ev(widget, `(async () => await ${inv('get_app_settings')})()`);
    check('settings restored', restored.persona !== marker);
  } catch (e) { check('settings roundtrip', false, e.message); }
}

// ── Cyber Cat picker: play all 19 clips ────────────────────────────────
const CLIP_NAMES = ['idle', 'thinking', 'conducting', 'working', 'juggling', 'building', 'carrying', 'sweeping', 'notification', 'happy', 'error', 'annoying', 'dragging', 'sleeping', 'mini-idle', 'mini-working', 'mini-alert', 'mini-happy', 'mini-sleeping'];
async function catButtonClick() {
  await ev(widget, `(() => { const b = [...document.querySelectorAll('button')].find(x => (x.title || '').includes('animations') || (x.title || '').includes('Playing')); b?.click(); return !!b; })()`);
  await sleep(500);
}
async function pickerOpen() {
  return ev(widget, `document.querySelectorAll('img[alt^="Cyber Cat "]').length`);
}
await ev(widget, `document.dispatchEvent(new MouseEvent('mouseover', {bubbles: true}))`);
await widget.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 130, y: 170 });
await sleep(600);
for (const name of CLIP_NAMES) {
  try {
    // Cat button toggles: with an override active it first clears to live,
    // so it can take two clicks to (re)open the picker.
    for (let attempt = 0; attempt < 3 && (await pickerOpen()) === 0; attempt++) {
      await catButtonClick();
    }
    const clicked = await ev(widget, `(() => { const img = [...document.querySelectorAll('img')].find(i => i.alt === 'Cyber Cat ${name}'); if (!img) return false; img.closest('button').click(); return true; })()`);
    await sleep(350);
    const src = await ev(widget, `document.querySelector('#root img')?.getAttribute('src')?.split('/').pop()?.replace(/-[A-Za-z0-9_-]{8}\\.gif$/, '.gif')`);
    check(`picker plays ${name}`, clicked && src === `cybercat-${name}.gif`, src);
  } catch (e) { check(`picker plays ${name}`, false, e.message); }
}
// Clear override back to live.
await catButtonClick();
await sleep(500);
check('picker override clears to live', !(await ev(widget, `document.querySelector('#root img')?.getAttribute('src')?.includes('juggling') ?? false`)));

// ── Voice / TTS ────────────────────────────────────────────────────────
try {
  const st = await ev(widget, `(async () => await ${inv('tts_status')})()`);
  check('tts_status engines', st.sapi_available === true, `piper=${st.piper_available} voices=${(st.piper_voices ?? []).join(',')}`);
  await ev(widget, `(async () => { await ${inv('speak_native_tts', '{text: "Dex verification test.", voice: "en_US-lessac-medium", engine: "piper", rate: 1.0}')}; return true; })()`);
  check('speak_native_tts piper accepted', true);
  await ev(widget, `(async () => { await ${inv('stop_native_tts')}; return true; })()`);
  check('stop_native_tts accepted', true);
} catch (e) { check('tts engines', false, e.message); }

try {
  await ev(widget, `(async () => await ${inv('start_assistant', '{mode: "toggle"}')})()`);
  const voiceState = async () => ev(widget, `(async () => { const v = await ${inv('get_voice_state')}; return typeof v === 'string' ? v : (v?.state ?? v?.status ?? ''); })()`);
  let state = '';
  for (let i = 0; i < 20 && state !== 'listening'; i++) {
    await sleep(250);
    state = await voiceState();
  }
  check('voice start -> listening', state === 'listening', state);
  try {
    await ev(widget, `(async () => await ${inv('stop_dictation')})()`);
  } catch {
    // Session may already have ended on silence — acceptable if not listening.
  }
  await sleep(1500);
  const after = await voiceState();
  check('voice stop leaves listening', after !== 'listening', after);
} catch (e) { check('voice start/stop', false, e.message); }

// ── System / context / privacy / skills / memory-adjacent commands ────
const probes = [
  ['get_system_stats', 'get_system_stats', {}, r => typeof r?.cpu_usage_pct === 'number'],
  ['list_desktop_windows', 'list_desktop_windows', {}, r => Array.isArray(r) && r.length > 0],
  ['get_privacy_policy', 'get_privacy_policy', {}, r => !!r && 'local_only_mode' in r],
  ['resolve_feature_flags', 'resolve_feature_flags', { flags: { voice_enabled: true, hands_free_enabled: false, agent_monitoring_enabled: true, attention_enabled: true, timeline_enabled: true, cloud_fallback_enabled: false } }, r => !!r],
  ['validate_egress_payload', 'validate_egress_payload', { payload: 'hello world', destination: 'https://example.com' }, () => true],
  ['get_timeline_snapshot', 'get_timeline_snapshot', { limit: 5 }, r => Array.isArray(r)],
  ['get_onboarding_status', 'get_onboarding_status', {}, r => !!r],
  ['get_environment_report', 'get_environment_report', {}, r => !!r],
  ['get_context_snapshot', 'get_context_snapshot', {}, r => !!r],
  ['list_skills', 'list_skills', {}, r => Array.isArray(r) && r.length > 0],
  ['list_models (local)', 'list_models', {}, r => Array.isArray(r)],
  ['get_language_profile', 'get_language_profile', {}, r => !!r],
  ['get_execution_history', 'get_execution_history', { limit: 3 }, r => Array.isArray(r)],
  ['run_preflight', 'run_preflight', {}, r => Array.isArray(r?.checks) && r.checks.length >= 5],
  ['get_log_directory', 'get_log_directory', {}, r => typeof r === 'string' && r.includes('Dex')],
];
for (const [name, cmd, args, ok] of probes) {
  try {
    const argsJson = JSON.stringify(args);
    const r = await ev(widget, `(async () => await window.__TAURI_INTERNALS__.invoke('${cmd}', ${argsJson}))()`);
    check(name, ok(r), Array.isArray(r) ? `n=${r.length}` : '');
  } catch (e) { check(name, false, e.message); }
}

try {
  await ev(widget, `(async () => await ${inv('add_dictionary_term', '{term: "__smoke__"}')})()`);
  const dict = await ev(widget, `(async () => await ${inv('get_dictionary')})()`);
  check('dictionary add', Array.isArray(dict) && dict.includes('__smoke__'));
  await ev(widget, `(async () => await ${inv('remove_dictionary_term', '{term: "__smoke__"}')})()`);
  const dict2 = await ev(widget, `(async () => await ${inv('get_dictionary')})()`);
  check('dictionary remove', !dict2.includes('__smoke__'));
} catch (e) { check('dictionary add/remove', false, e.message); }

// ── Real LLM execution ─────────────────────────────────────────────────
try {
  const execId = await ev(widget, `(async () => await ${inv('start_execution', '{goal: "What is 12 times 9? Answer in one short sentence."}')})()`);
  let status = '';
  for (let i = 0; i < 60; i++) {
    await sleep(1500);
    const e = await ev(widget, `(async () => await ${inv('get_execution', `{executionId: '${execId}'}`)})()`);
    status = e?.status ?? '';
    if (status === 'completed' || status === 'failed' || status === 'cancelled') break;
    if (status === 'waiting_approval') {
      const step = (e.steps ?? []).find(x => x.status === 'waiting_approval');
      if (step) await ev(widget, `(async () => await ${inv('approve_step', `{executionId: '${execId}', stepId: '${step.id ?? step.step_id}', approved: true}`)})()`);
    }
  }
  check('real execution completes', status === 'completed', `exec=${execId} status=${status}`);
} catch (e) { check('real execution', false, e.message); }

// ── Pet window hide/show (restores visible) ────────────────────────────
try {
  await ev(main, `(async () => await ${inv('hide_pet_window')})()`);
  await sleep(800);
  await ev(main, `(async () => await ${inv('show_pet_window')})()`);
  await sleep(800);
  check('pet hide/show cycle', true);
} catch (e) { check('pet hide/show', false, e.message); }

const passed = results.filter(r => r.ok).length;
console.log(`\nSMOKE SUMMARY: ${passed}/${results.length} passed`);
for (const r of results.filter(r => !r.ok)) console.log('  FAILED:', r.name, '—', r.detail);
process.exit(passed === results.length ? 0 : 1);
