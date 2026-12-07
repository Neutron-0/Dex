import test from 'node:test';
import assert from 'node:assert/strict';
import { PROVIDER_PRESETS } from '../src/features/settings/providerPresets.ts';

test('PROVIDER_PRESETS defines valid presets for all major providers', () => {
  const expected = ['openrouter', 'nvidia', 'groq', 'grok', 'gemini', 'deepseek', 'openai', 'anthropic', 'ollama', 'custom'];
  for (const key of expected) {
    const preset = PROVIDER_PRESETS[key];
    assert.ok(preset, `Missing provider preset for ${key}`);
    assert.equal(preset.name, key);
    assert.ok(preset.label.length > 0);
    if (key !== 'custom') {
      assert.ok(preset.defaultBaseUrl.startsWith('http'), `Invalid base URL for ${key}: ${preset.defaultBaseUrl}`);
      assert.ok(preset.defaultModel.length > 0, `Missing default model for ${key}`);
    }
  }
});

test('tauriBridge safeInvoke returns deterministic browser mock fallback when outside Tauri', async () => {
  const { isTauri, safeInvoke } = await import('../src/services/tauriBridge.ts');
  assert.equal(isTauri(), false);

  const settings = await safeInvoke<Record<string, unknown>>('get_app_settings');
  assert.equal(settings.theme, 'dark');
  assert.equal(settings.local_only_mode, true);

  const privacy = await safeInvoke<Record<string, unknown>>('get_privacy_policy');
  assert.equal(privacy.local_only_mode, true);
  assert.equal(privacy.allow_cloud_egress, false);

  const execId = await safeInvoke<string>('start_execution', { goal: 'Test goal' });
  assert.ok(execId.startsWith('exec_browser_'));
});

test('usePrivacyStore updates policy and resolves capabilities cleanly', async () => {
  const { usePrivacyStore } = await import('../src/stores/privacyStore.ts');
  const store = usePrivacyStore.getState();
  assert.equal(store.policy.local_only_mode, true);

  await store.updatePolicy({ allow_screen_capture: true });
  assert.equal(usePrivacyStore.getState().policy.allow_screen_capture, true);

  await store.updatePolicy({ local_only_mode: true, allow_cloud_egress: false });
  assert.equal(usePrivacyStore.getState().policy.local_only_mode, true);
  assert.equal(usePrivacyStore.getState().policy.allow_cloud_egress, false);
});

test('useExecutionStore tracks execution lifecycle and approval resolution', async () => {
  const { useExecutionStore } = await import('../src/stores/executionStore.ts');
  const store = useExecutionStore.getState();

  const execId = await store.startExecution('Check system stats');
  assert.ok(execId.startsWith('exec_browser_'));

  await store.approveStep('step_1', true);
  await store.cancelExecution();
  assert.equal(useExecutionStore.getState().status, 'cancelled');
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
