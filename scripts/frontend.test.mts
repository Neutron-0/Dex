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
