import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

test('tauriBridge safeInvoke returns deterministic browser mock fallback when outside Tauri', async () => {
  const { isTauri, safeInvoke } = await import('../src/services/tauriBridge.ts');
  assert.equal(isTauri(), false);

  const settings = await safeInvoke<Record<string, unknown>>('get_app_settings');
  assert.equal(settings.model, 'Holo3.1-4B');
  assert.equal(settings.llama_port, 8080);
  assert.equal('api_key' in settings, false);
  assert.equal(typeof settings.llama_binary_path, 'string');
  assert.equal(typeof settings.base_url, 'string');

  const privacy = await safeInvoke<Record<string, unknown>>('get_privacy_policy');
  assert.equal(privacy.local_only_mode, true);
  assert.equal(privacy.allow_cloud_egress, false);

  const execId = await safeInvoke<string>('start_execution', { goal: 'Test goal' });
  assert.ok(execId.startsWith('exec_browser_'));
});

test('tauriBridge mock execution shapes match Rust contracts', async () => {
  const { safeInvoke } = await import('../src/services/tauriBridge.ts');

  const history = await safeInvoke<Array<Record<string, unknown>>>('get_execution_history', { limit: 5 });
  assert.ok(Array.isArray(history) && history.length >= 1);
  for (const item of history) {
    assert.equal(typeof item.id, 'string');
    assert.equal(typeof item.goal, 'string');
    assert.equal(typeof item.status, 'string');
    assert.equal(typeof item.created_at_ms, 'number');
    assert.equal(typeof item.step_count, 'number');
    assert.equal(typeof item.has_error, 'boolean');
    assert.equal('created_at_utc' in item, false, 'stale summary field name');
    assert.equal('total_steps' in item, false, 'stale summary field name');
  }

  const exec = await safeInvoke<Record<string, unknown>>('get_execution', { executionId: 'exec_1' });
  assert.equal(typeof exec.id, 'string');
  assert.equal(typeof exec.created_at_ms, 'number');
  assert.equal(typeof exec.updated_at_ms, 'number');
  assert.ok(Array.isArray(exec.plan_history));
  const steps = exec.steps as Array<Record<string, unknown>>;
  assert.ok(steps.length >= 1);
  const stepStatuses = ['pending', 'waiting_approval', 'executing', 'success', 'failed', 'skipped', 'cancelled'];
  for (const step of steps) {
    assert.equal(typeof step.id, 'string');
    assert.equal(typeof step.tool_name === 'string' || step.tool_name === null, true);
    assert.ok(stepStatuses.includes(step.status as string), `unexpected step status ${String(step.status)}`);
    assert.equal(Array.isArray(step.dependencies), true);
    assert.equal('step_id' in step, false, 'stale step id field name');
    assert.equal('tool_id' in step, false, 'stale tool id field name');
  }
});

test('listenOwned replaces same-key registrations instead of stacking', async () => {
  const { listenOwned } = await import('../src/services/tauriBridge.ts');
  await listenOwned('test:key', 'voice:event', () => {});
  await listenOwned('test:key', 'voice:event', () => {});
  const registry = (globalThis as unknown as Record<string, Map<string, unknown>>)['__dexOwnedListeners'];
  assert.ok(registry instanceof Map);
  assert.equal(registry.has('test:key'), true);
});

test('usePrivacyStore updates policy and resolves capabilities cleanly', async () => {
  const { usePrivacyStore } = await import('../src/stores/privacyStore.ts');
  const store = usePrivacyStore.getState();

  // The policy must be read from the backend before it may be written:
  // the local defaults are guesses and must never overwrite permissions.
  await assert.rejects(
    () => store.updatePolicy({ allow_screen_capture: true }),
    /could not be loaded/i,
    'writing an unread policy must be refused'
  );
  assert.equal(usePrivacyStore.getState().policyLoaded, false);

  await usePrivacyStore.getState().fetchPolicy();
  assert.equal(usePrivacyStore.getState().policyLoaded, true);

  await usePrivacyStore.getState().updatePolicy({ allow_screen_capture: true });
  assert.equal(usePrivacyStore.getState().policy.allow_screen_capture, true);

  await usePrivacyStore.getState().updatePolicy({ local_only_mode: true, allow_cloud_egress: false });
  assert.equal(usePrivacyStore.getState().policy.local_only_mode, true);
  assert.equal(usePrivacyStore.getState().policy.allow_cloud_egress, false);
});

test('useExecutionStore tracks execution lifecycle and approval resolution', async () => {
  const { useExecutionStore } = await import('../src/stores/executionStore.ts');
  const store = useExecutionStore.getState();

  const execId = await store.startExecution('Check system stats');
  assert.ok(execId.startsWith('exec_browser_'));

  // The approval carries the execution it belongs to.
  await useExecutionStore.getState().approveStep(execId, 'step_1', true);
  await useExecutionStore.getState().cancelExecution();
  assert.equal(useExecutionStore.getState().status, 'cancelled');
});

test('useExecutionStore refuses to hijack a live run with a history entry', async () => {
  const { useExecutionStore } = await import('../src/stores/executionStore.ts');
  const store = useExecutionStore.getState();

  const execId = await store.startExecution('Live run');
  await assert.rejects(
    () => useExecutionStore.getState().loadExecution('exec_demo_1'),
    /already active|while another run is active/i,
    'loading history during a live run must be refused'
  );
  assert.equal(useExecutionStore.getState().currentExecution?.id, execId);
  await useExecutionStore.getState().cancelExecution();
});

test('usePetStore synchronizes mood with ExecutionEvent lifecycle', async () => {
  const { usePetStore } = await import('../src/stores/petStore.ts');
  const store = usePetStore.getState();

  store.processEvent({
    type: 'ExecutionStarted',
    payload: { execution_id: 'e1', goal: 'Test', timestamp_ms: 1 },
  });
  assert.equal(usePetStore.getState().mood, 'thinking');

  store.processEvent({
    type: 'ExecutionCompleted',
    payload: { execution_id: 'e1', final_answer: 'Done', total_duration_ms: 10, timestamp_ms: 2 },
  });
  assert.equal(usePetStore.getState().mood, 'happy');

  store.processEvent({
    type: 'ExecutionFailed',
    payload: { execution_id: 'e1', error: 'Boom', timestamp_ms: 3 },
  });
  assert.equal(usePetStore.getState().mood, 'error');
});

test('pet boot surface is gated to the floating pet window only', async () => {
  const { shouldShowPetBootSurface } = await import('../src/features/widget/petBootSurface.ts');

  // Native widget window at 125% DPI is 260x320 logical px.
  assert.equal(shouldShowPetBootSurface({ windowParam: null, innerWidth: 260, innerHeight: 320 }), true);
  // Browser preview can force the label regardless of size.
  assert.equal(shouldShowPetBootSurface({ windowParam: 'widget', innerWidth: 1280, innerHeight: 860 }), true);
  // Dashboard and fullscreen overlay must never paint a pet stand-in,
  // even if a browser preview happens to be narrow.
  assert.equal(shouldShowPetBootSurface({ windowParam: 'main', innerWidth: 300, innerHeight: 300 }), false);
  assert.equal(shouldShowPetBootSurface({ windowParam: null, innerWidth: 1280, innerHeight: 860 }), false);
  assert.equal(shouldShowPetBootSurface({ windowParam: null, innerWidth: 960, innerHeight: 640 }), false);
  assert.equal(shouldShowPetBootSurface({ windowParam: null, innerWidth: 1920, innerHeight: 1080 }), false);
  // An explicit non-widget label (even empty) disables it, matching index.html.
  assert.equal(shouldShowPetBootSurface({ windowParam: '', innerWidth: 260, innerHeight: 320 }), false);
  // Degenerate measurements must not enable it.
  assert.equal(shouldShowPetBootSurface({ windowParam: null, innerWidth: 0, innerHeight: 0 }), false);
  assert.equal(shouldShowPetBootSurface({ windowParam: null, innerWidth: NaN, innerHeight: NaN }), false);
});

test('dismissPetBootSurface is idempotent and safe without a DOM', async () => {
  const { dismissPetBootSurface, PET_BOOT_ROOT_CLASS } = await import('../src/features/widget/petBootSurface.ts');

  assert.equal(dismissPetBootSurface(null), false);
  assert.equal(dismissPetBootSurface(undefined), false);

  const classes = new Set<string>([PET_BOOT_ROOT_CLASS]);
  let nodePresent = true;
  let removals = 0;
  const fakeDoc = {
    documentElement: {
      classList: {
        contains: (name: string) => classes.has(name),
        remove: (name: string) => classes.delete(name),
      },
    },
    getElementById: (id: string) => {
      if (id !== 'dex-boot-pet' || !nodePresent) return null;
      return {
        remove: () => {
          nodePresent = false;
          removals += 1;
        },
      };
    },
  } as unknown as Document;

  assert.equal(dismissPetBootSurface(fakeDoc), true);
  assert.equal(classes.has(PET_BOOT_ROOT_CLASS), false);
  assert.equal(nodePresent, false);
  assert.equal(removals, 1);

  // Second call is a no-op.
  assert.equal(dismissPetBootSurface(fakeDoc), false);
  assert.equal(removals, 1);
});

test('index.html paints the pet stand-in before the JS bundle can boot', () => {
  const html = readFileSync('index.html', 'utf8');

  // The stand-in is the Cyber Cat idle animation shipped in public/: it must
  // not wait for the JS bundle, so a slow/failed Vite/React boot still
  // shows the pet (the actual "pet never appears" failure).
  assert.match(html, /id="dex-boot-pet"/);
  assert.match(html, /html\.dex-widget-boot/);
  assert.match(html, /<img[^>]*src="\/dex-boot-cat\.gif"/);

  // The gate runs from an external head script (CSP: no inline scripts),
  // before the body/module script is parsed.
  const boot = readFileSync('public/boot.js', 'utf8');
  assert.match(html, /<script src="\/boot\.js"><\/script>/);
  assert.match(boot, /classList\.add\('dex-widget-boot'\)/);
  const gateIndex = html.indexOf('/boot.js');
  const markupIndex = html.indexOf('id="dex-boot-pet"');
  const moduleIndex = html.indexOf('/src/main.tsx');
  assert.ok(gateIndex > 0 && gateIndex < markupIndex, 'boot gate must run before the stand-in markup');
  assert.ok(markupIndex < moduleIndex, 'stand-in must exist before the app module script tag');

  // It must be a sibling of #root, because React clears #root on mount.
  assert.match(html, /<div id="root"[^>]*><\/div>\s*(?:<!--[\s\S]*?-->\s*)?<div id="dex-boot-pet"/);
});

test('Cyber Cat state resolution maps real assistant states without flicker', async () => {
  const { resolveCyberCatState } = await import('../src/features/pet/cyberCatState.ts');
  const base = {
    voiceState: 'idle',
    execStatus: 'idle',
    mood: 'idle',
    isSpeaking: false,
    isDragging: false,
    isSleeping: false,
    stepCount: 0,
  };

  assert.equal(resolveCyberCatState(base), 'idle');
  assert.equal(resolveCyberCatState({ ...base, isDragging: true, execStatus: 'failed' }), 'dragging');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'failed' }), 'error');
  assert.equal(resolveCyberCatState({ ...base, mood: 'annoyed' }), 'annoyed');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'waiting_approval', stepCount: 3 }), 'approval');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'recovering' }), 'sweeping');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'verifying' }), 'carrying');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'planning', stepCount: 3 }), 'conducting');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'planning', stepCount: 1 }), 'conducting');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'received' }), 'conducting');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'executing', stepCount: 1 }), 'working');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'executing', stepCount: 2 }), 'juggling');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'executing', stepCount: 5 }), 'building');
  // Between steps: a finished step's result is carried into the next one.
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'executing', stepCount: 2, completedStepCount: 1 }), 'carrying');
  // Elapsed-time escalation: one long step still reaches juggling/building.
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'executing', stepCount: 1, executingSecs: 7 }), 'juggling');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'executing', stepCount: 1, executingSecs: 25 }), 'building');
  assert.equal(resolveCyberCatState({ ...base, voiceState: 'listening' }), 'listening');
  assert.equal(resolveCyberCatState({ ...base, voiceState: 'routing' }), 'thinking');
  assert.equal(resolveCyberCatState({ ...base, isSpeaking: true }), 'speaking');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'completed' }), 'happy');
  assert.equal(resolveCyberCatState({ ...base, isSleeping: true }), 'sleeping');
  // Reachable carrying/sweeping triggers in the real frontend store statuses:
  // completion beat carries the result; cancel/replan sweep up.
  assert.equal(resolveCyberCatState({ ...base, recentlyCompleted: true }), 'carrying');
  assert.equal(resolveCyberCatState({ ...base, recentlyCancelled: true }), 'sweeping');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'replanning' }), 'building');
  assert.equal(resolveCyberCatState({ ...base, execStatus: 'cancelled' }), 'idle');
});

test('prepareSpeechText makes assistant text speak naturally', async () => {
  const { prepareSpeechText, VOICE_AUDITION_TEXT, PIPER_VOICES } = await import('../src/services/ttsService.ts');
  assert.equal(prepareSpeechText('**Hello**   world\nnext line'), 'Hello world next line.');
  assert.equal(prepareSpeechText('Done.'), 'Done.');
  assert.ok(VOICE_AUDITION_TEXT.includes('Dex'));
  assert.ok(PIPER_VOICES.length >= 3);
  assert.ok(PIPER_VOICES.every((v) => v.id.endsWith('-medium')));
});

test('status narration is never spoken, responses are', async () => {
  const { isStatusNarration } = await import('../src/services/ttsService.ts');
  assert.equal(isStatusNarration('Processing: Opening Spotify'), true);
  assert.equal(isStatusNarration('Thinking...'), true);
  assert.equal(isStatusNarration('Listening...'), true);
  assert.equal(isStatusNarration('Working on it'), true);
  assert.equal(isStatusNarration('Transcribing audio'), true);
  assert.equal(isStatusNarration('Done — Spotify is now playing your playlist.'), false);
  assert.equal(isStatusNarration('The weather in Madurai is hot and humid today.'), false);
  assert.equal(isStatusNarration('Working from home can be productive if you plan your day well.'), false);
});

test('voice store keeps progress narration visual-only', async () => {
  const { useVoiceStore } = await import('../src/stores/voiceStore.ts');
  const store = useVoiceStore.getState();
  store.handleVoiceEvent({
    type: 'AssistantActionStarted',
    payload: { session_id: 's1', action_text: 'Opening Spotify', is_deterministic: true },
  } as never);
  assert.equal(useVoiceStore.getState().assistantFeedback, null, 'started narration must not become speakable feedback');
  assert.match(useVoiceStore.getState().actionStatus ?? '', /Processing: Opening Spotify/);

  store.handleVoiceEvent({
    type: 'AssistantActionCompleted',
    payload: { session_id: 's1', action_text: 'Opening Spotify', result_summary: 'Spotify is open.', duration_ms: 10 },
  } as never);
  assert.equal(useVoiceStore.getState().assistantFeedback, 'Spotify is open.');
  assert.equal(useVoiceStore.getState().actionStatus, null);
});

test('every supplied Cyber Cat GIF is imported and reachable from a state', () => {
  const assetsModule = readFileSync('src/features/pet/cyberCatAssets.ts', 'utf8');
  const expected = [
    'cybercat-annoying.gif',
    'cybercat-building.gif',
    'cybercat-carrying.gif',
    'cybercat-conducting.gif',
    'cybercat-dragging.gif',
    'cybercat-error.gif',
    'cybercat-happy.gif',
    'cybercat-idle.gif',
    'cybercat-juggling.gif',
    'cybercat-notification.gif',
    'cybercat-sleeping.gif',
    'cybercat-sweeping.gif',
    'cybercat-thinking.gif',
    'cybercat-working.gif',
    'cybercat-mini-alert.gif',
    'cybercat-mini-happy.gif',
    'cybercat-mini-idle.gif',
    'cybercat-mini-sleeping.gif',
    'cybercat-mini-working.gif',
  ];
  for (const file of expected) {
    assert.ok(assetsModule.includes(`assets/cybercat/${file}`), `${file} must be imported by cyberCatAssets.ts`);
    assert.ok(readFileSync(`src/assets/cybercat/${file}`).length > 0, `${file} must exist in src/assets/cybercat`);
  }
  // The boot stand-in is the idle animation, shipped statically.
  assert.ok(readFileSync('public/dex-boot-cat.gif').length > 0);
  // Settings gallery displays the complete pack with labels.
  assert.ok(assetsModule.includes('CYBERCAT_GALLERY'), 'all clips must be listed in the gallery');
  for (const label of ['conducting', 'juggling', 'building', 'carrying', 'sweeping', 'mini-sleeping']) {
    assert.ok(assetsModule.includes(`name: '${label}'`), `gallery label ${label} missing`);
  }
  // Every gallery clip carries an explicit state + variant for the picker.
  assert.equal((assetsModule.match(/state: '/g) ?? []).length >= 19, true, 'gallery must map all 19 clips to states');
  assert.equal((assetsModule.match(/mini: (true|false)/g) ?? []).length >= 19, true, 'gallery must mark mini variants');
});

test('Cyber Cat GIF frame delays stay at original speed (not sped up)', () => {
  const firstDelayCs = (file: string): number => {
    const buf = readFileSync(file);
    for (let i = 0; i + 6 < buf.length; i++) {
      if (buf[i] === 0x21 && buf[i + 1] === 0xf9) {
        return buf[i + 4] | (buf[i + 5] << 8);
      }
    }
    throw new Error(`no GCE delay found in ${file}`);
  };
  const files = [
    'cybercat-annoying.gif', 'cybercat-building.gif', 'cybercat-carrying.gif', 'cybercat-conducting.gif',
    'cybercat-dragging.gif', 'cybercat-error.gif', 'cybercat-happy.gif', 'cybercat-idle.gif',
    'cybercat-juggling.gif', 'cybercat-notification.gif', 'cybercat-sleeping.gif', 'cybercat-sweeping.gif',
    'cybercat-thinking.gif', 'cybercat-working.gif', 'cybercat-mini-alert.gif', 'cybercat-mini-happy.gif',
    'cybercat-mini-idle.gif', 'cybercat-mini-sleeping.gif', 'cybercat-mini-working.gif',
  ];
  for (const f of files) {
    const d = firstDelayCs(`src/assets/cybercat/${f}`);
    assert.ok(d >= 9, `${f} first frame delay ${d}cs must stay near original 100ms (no speed-up)`);
  }
  assert.ok(firstDelayCs('public/dex-boot-cat.gif') >= 9);
});

test('history utils filter and format execution summaries', async () => {
  const { filterHistoryByQuery, formatDurationMs, formatHistoryDate, statusTone } =
    await import('../src/features/history/historyUtils.ts');
  const items = [
    { id: 'exec_1', goal: 'Launch notepad and type notes', status: 'completed', created_at_ms: 1700000000000, duration_ms: 1500, step_count: 3, has_error: false },
    { id: 'exec_2', goal: 'Delete old downloads', status: 'failed', created_at_ms: 1700000001000, duration_ms: null, step_count: 1, has_error: true, dry_run: true },
  ] as never[];
  assert.equal(filterHistoryByQuery(items, '').length, 2);
  assert.equal(filterHistoryByQuery(items, 'notepad').length, 1);
  assert.equal(filterHistoryByQuery(items, 'FAILED').length, 1);
  assert.equal(filterHistoryByQuery(items, 'exec_2').length, 1);
  assert.equal(filterHistoryByQuery(items, 'nope').length, 0);
  assert.equal(formatDurationMs(250), '250 ms');
  assert.equal(formatDurationMs(1500), '1.5 s');
  assert.equal(formatDurationMs(90000), '1m 30s');
  assert.equal(formatDurationMs(null), '—');
  assert.equal(formatDurationMs(undefined), '—');
  assert.equal(formatHistoryDate(0), 'Unknown date');
  assert.ok(formatHistoryDate(1700000000000).length > 4);
  assert.match(statusTone('completed'), /emerald/);
  assert.match(statusTone('failed'), /rose/);
  assert.match(statusTone('waiting_approval'), /amber/);
});

test('autonomy ceiling options are configurable-only and default to tier2', async () => {
  const { AUTONOMY_TIER_OPTIONS, describeAutonomyTier } = await import(
    '../src/features/settings/autonomyTiers.ts'
  );
  assert.deepEqual(
    AUTONOMY_TIER_OPTIONS.map((o) => o.value),
    ['tier0', 'tier1', 'tier2'],
  );
  for (const option of AUTONOMY_TIER_OPTIONS) {
    assert.ok(option.label.length > 0);
    assert.ok(option.detail.length > 20, `detail too short for ${option.value}`);
  }
  assert.ok(
    AUTONOMY_TIER_OPTIONS.every((o) => o.value !== ('tier3' as never) && o.value !== ('tier4' as never)),
    'approval/blocked tiers must not be selectable',
  );
  assert.equal(describeAutonomyTier(undefined).value, 'tier2');
  assert.equal(describeAutonomyTier('bogus').value, 'tier2');
  assert.equal(describeAutonomyTier('tier0').value, 'tier0');
  assert.match(describeAutonomyTier('tier2').detail, /always ask/i);
});

test('payload utils extract images and bound previews', async () => {
  const { extractImageDataUrl, formatPayloadPreview, describePayload } = await import(
    '../src/features/graph/payloadUtils.ts'
  );

  assert.equal(extractImageDataUrl({ image_base64: 'aGVsbG8=' }), 'data:image/png;base64,aGVsbG8=');
  assert.equal(
    extractImageDataUrl({ base64_png: 'aGVsbG8=', bytes: 5 }),
    'data:image/png;base64,aGVsbG8=',
    'take_screenshot payloads use base64_png',
  );
  assert.equal(
    extractImageDataUrl({ screenshot: 'aGk=', mime_type: 'image/webp' }),
    'data:image/webp;base64,aGk=',
  );
  assert.equal(extractImageDataUrl('data:image/jpeg;base64,abcd'), 'data:image/jpeg;base64,abcd');
  assert.equal(extractImageDataUrl({ image_base64: '!!!not base64!!!' }), null, 'non-base64 text must not become an img src');
  assert.equal(extractImageDataUrl({ text: 'hello' }), null);
  assert.equal(extractImageDataUrl(null), null);
  assert.equal(extractImageDataUrl(42), null);

  const long = formatPayloadPreview({ a: 'x'.repeat(5000) }, 100);
  assert.ok(long.length < 250, 'preview must be bounded');
  assert.ok(long.includes('truncated'), 'truncation must be visible');
  assert.ok(formatPayloadPreview({ a: 1 }).includes('"a": 1'));

  assert.equal(describePayload({ image_base64: 'aGk=' }), 'image');
  assert.equal(describePayload([1, 2, 3]), '3 items');
  assert.equal(describePayload({ a: 1, b: 2 }), 'object (a, b)');
  assert.equal(describePayload(null), 'no payload');
  assert.equal(describePayload('plain'), 'string');
});

test('execution store loadExecution + clearLoadedExecution (history replay path)', async () => {
  const { useExecutionStore } = await import('../src/stores/executionStore.ts');
  const { useGraphStore } = await import('../src/stores/graphStore.ts');
  const store = useExecutionStore.getState();

  await store.loadExecution('exec_1');
  const loaded = useExecutionStore.getState().currentExecution;
  assert.ok(loaded, 'loadExecution should populate currentExecution from history');
  assert.equal(typeof loaded.id, 'string');
  assert.ok(Array.isArray(loaded.steps));

  // Graph must be rebuilt from the loaded steps (no PlanCreated event
  // fires for history replay): input node + one node per step.
  const graphNodes = useGraphStore.getState().nodes;
  assert.equal(
    graphNodes.length,
    1 + loaded.steps.length,
    'graph should contain input node plus one node per loaded step',
  );
  assert.ok(
    graphNodes.some((n) => n.id === `step-${loaded.steps[0].id}`),
    'graph should contain the first loaded step node',
  );

  // While executing, clearing is refused (live run must not be wiped).
  await store.startExecution('Check system stats');
  assert.equal(useExecutionStore.getState().isExecuting, true);
  assert.equal(useExecutionStore.getState().clearLoadedExecution(), false);
  assert.ok(useExecutionStore.getState().currentExecution);

  await store.cancelExecution();
  assert.equal(useExecutionStore.getState().clearLoadedExecution(), true);
  assert.equal(useExecutionStore.getState().currentExecution, null);
  assert.equal(useExecutionStore.getState().status, 'idle');
});

test('resolveInitialTab and normalizeTab resolve assistant-first routes and legacy aliases', async () => {
  const { resolveInitialTab, normalizeTab, getTabLabel } = await import('../src/layout/tabUtils.ts');
  assert.equal(resolveInitialTab(''), 'assistant');
  assert.equal(resolveInitialTab('?tab=assistant'), 'assistant');
  assert.equal(resolveInitialTab('?tab=chat'), 'assistant');
  assert.equal(resolveInitialTab('?tab=scheduler'), 'automations');
  assert.equal(resolveInitialTab('?tab=timeline'), 'activity');
  assert.equal(resolveInitialTab('?tab=history'), 'activity');
  assert.equal(resolveInitialTab('?tab=settings'), 'settings');
  assert.equal(resolveInitialTab('?window=main&tab=diagnostics'), 'diagnostics');
  assert.equal(resolveInitialTab('?tab=not_a_real_tab'), 'assistant');
  assert.equal(resolveInitialTab('?tab=__proto__'), 'assistant');
  assert.equal(normalizeTab('voice'), 'voice');
  assert.equal(normalizeTab('conversations'), 'conversations');
  assert.equal(getTabLabel('automations'), 'Automations');
});

test('useThemeStore switches themes, accents, density, and sidebar collapse', async () => {
  const { useThemeStore } = await import('../src/stores/themeStore.ts');
  useThemeStore.getState().setThemeMode('light');
  assert.equal(useThemeStore.getState().themeMode, 'light');
  assert.equal(useThemeStore.getState().resolvedTheme, 'light');

  useThemeStore.getState().setAccent('blue');
  assert.equal(useThemeStore.getState().accent, 'blue');

  useThemeStore.getState().setDensity('compact');
  assert.equal(useThemeStore.getState().density, 'compact');

  useThemeStore.getState().setSidebarCollapsed(true);
  assert.equal(useThemeStore.getState().sidebarCollapsed, true);

  useThemeStore.getState().resetAppearance();
  assert.equal(useThemeStore.getState().themeMode, 'system');
  assert.equal(useThemeStore.getState().accent, 'indigo');
  assert.equal(useThemeStore.getState().sidebarCollapsed, false);
});

test('useConversationStore and useChatStore persist, rename, pin, archive, restore, and delete conversations', async () => {
  const { useConversationStore, deriveConversationTitle } = await import('../src/stores/conversationStore.ts');
  const { useChatStore } = await import('../src/stores/chatStore.ts');

  assert.equal(deriveConversationTitle('   Hello   Dex  '), 'Hello Dex');
  assert.equal(deriveConversationTitle(''), 'New conversation');

  // Starts empty (no fabricated conversations)
  await useConversationStore.getState().fetchConversations(true);
  assert.equal(useConversationStore.getState().conversations.length, 0);

  const conv = await useConversationStore.getState().createConversation('Morning check');
  assert.equal(useConversationStore.getState().activeConversationId, conv.id);

  const msgId = useChatStore.getState().addMessage({ role: 'user', content: 'Check system health' });
  assert.ok(msgId);
  await new Promise((r) => setTimeout(r, 20));

  await useConversationStore.getState().renameConversation(conv.id, 'System Health Check');
  await useConversationStore.getState().pinConversation(conv.id, true);
  await useConversationStore.getState().fetchConversations(false);
  assert.equal(useConversationStore.getState().conversations[0].title, 'System Health Check');
  assert.equal(useConversationStore.getState().conversations[0].pinned, true);

  // Archive hides from default list, shows in archived list, and restore brings it back
  await useConversationStore.getState().archiveConversation(conv.id, true);
  await useConversationStore.getState().fetchConversations(false);
  assert.equal(useConversationStore.getState().conversations.length, 0);

  await useConversationStore.getState().archiveConversation(conv.id, false);
  await useConversationStore.getState().fetchConversations(false);
  assert.equal(useConversationStore.getState().conversations.length, 1);

  // Reopen hydrates messages into chatStore
  useChatStore.getState().startNewChat();
  assert.equal(useChatStore.getState().messages.length, 0);
  await useChatStore.getState().openConversation(conv.id);
  assert.equal(useChatStore.getState().messages.length, 1);
  assert.equal(useChatStore.getState().messages[0].content, 'Check system health');

  // Delete removes conversation
  await useConversationStore.getState().deleteConversation(conv.id);
  await useConversationStore.getState().fetchConversations(true);
  assert.equal(useConversationStore.getState().conversations.length, 0);
});

test('getExecutionProgressText returns conversational status without fake percentages', async () => {
  const { getExecutionProgressText } = await import('../src/features/chat/TaskDetailsDrawer.tsx');
  assert.equal(getExecutionProgressText('running', []), 'Understanding your request…');
  assert.equal(
    getExecutionProgressText('running', [{ stepNumber: 1, intent: 'Checking disk space', status: 'executing' }]),
    'Checking disk space…'
  );
  assert.equal(getExecutionProgressText('waiting_approval', []), 'Waiting for your approval…');
  assert.equal(
    getExecutionProgressText('completed', [{ stepNumber: 1, intent: 'Done', status: 'success' }]),
    'Completed 1 action'
  );
});
