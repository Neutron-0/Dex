import React, { useEffect, useState } from 'react';
import { Cpu, CheckCircle2, AlertCircle, Loader2, FolderOpen, Play, Square, RotateCw } from 'lucide-react';
import { AppSettings } from '../../types/settings';
import { safeInvoke } from '../../services/tauriBridge';

interface LlamaServerStatus {
  running: boolean;
  healthy: boolean;
  pid: number | null;
  port: number;
  base_url: string;
  restarts: number;
  last_error: string | null;
}

interface LlamaServerSettingsSectionProps {
  settings: AppSettings;
  setSettings: React.Dispatch<React.SetStateAction<AppSettings>>;
}

export const LlamaServerSettingsSection: React.FC<LlamaServerSettingsSectionProps> = ({
  settings,
  setSettings,
}) => {
  const [testing, setTesting] = useState(false);
  const [serverBusy, setServerBusy] = useState(false);
  const [status, setStatus] = useState<LlamaServerStatus | null>(null);
  const [testResult, setTestResult] = useState<{ ok: boolean; msg: string } | null>(null);

  const refreshStatus = async () => {
    try {
      const s = await safeInvoke<LlamaServerStatus>('llama_server_status');
      setStatus(s);
    } catch (e) {
      setTestResult({ ok: false, msg: `Could not read llama-server status: ${String(e)}` });
    }
  };

  useEffect(() => {
    void refreshStatus();
  }, []);

  const handleLifecycle = async (cmd: 'start_llama_server' | 'stop_llama_server' | 'restart_llama_server') => {
    setServerBusy(true);
    setTestResult(null);
    try {
      const s = await safeInvoke<LlamaServerStatus>(
        cmd,
        cmd === 'stop_llama_server' ? undefined : { settings },
      );
      setStatus(s);
      setTestResult({
        ok: cmd === 'stop_llama_server' ? true : s.healthy,
        msg: cmd === 'stop_llama_server' ? 'llama-server stopped' : `llama-server healthy on 127.0.0.1:${s.port}`,
      });
    } catch (e) {
      setTestResult({ ok: false, msg: String(e) });
    } finally {
      setServerBusy(false);
    }
  };

  const handleTest = async () => {
    setTesting(true);
    setTestResult(null);
    try {
      const msg = await safeInvoke<string>('test_llm_connection', { settings });
      setTestResult({ ok: true, msg });
    } catch (e) {
      setTestResult({ ok: false, msg: String(e) });
    } finally {
      setTesting(false);
    }
  };

  return (
    <section className="p-5 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-4">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Cpu className="w-4 h-4 text-[var(--accent)]" />
          <h3 className="text-sm font-semibold text-[var(--text-primary)]">
            Local Holo3.1-4B (llama.cpp Vulkan Server)
          </h3>
        </div>
        <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-[var(--accent-soft)] text-[var(--accent)] border border-[var(--accent-border)]/30">
          127.0.0.1:{settings.llama_port || 8080}
        </span>
      </div>

      <p className="text-xs text-[var(--text-secondary)]">
        Dex runs exclusively on your local <code className="text-[var(--accent)]">llama-server</code>{' '}
        with <strong className="text-[var(--text-primary)]">Holo3.1-4B Q8_0</strong> and its{' '}
        <code className="text-[var(--accent)]">mmproj</code> vision file. No cloud LLM APIs or keys.
      </p>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
        <label className="space-y-1">
          <span className="text-[var(--text-secondary)] flex items-center gap-1">
            <FolderOpen className="w-3 h-3" /> llama-server Binary Path
          </span>
          <input
            type="text"
            value={settings.llama_binary_path}
            onChange={(e) => setSettings({ ...settings, llama_binary_path: e.target.value })}
            placeholder="llama-server"
            className="w-full px-3 py-2 rounded-xl bg-[var(--bg-input)] border border-[var(--border-subtle)] text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-border)]"
          />
        </label>

        <label className="space-y-1">
          <span className="text-[var(--text-secondary)]">Model Name</span>
          <input
            type="text"
            value={settings.model}
            onChange={(e) => setSettings({ ...settings, model: e.target.value })}
            placeholder="Holo3.1-4B"
            className="w-full px-3 py-2 rounded-xl bg-[var(--bg-input)] border border-[var(--border-subtle)] text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-border)]"
          />
        </label>

        <label className="space-y-1 md:col-span-2">
          <span className="text-[var(--text-secondary)]">Holo3.1-4B Q8_0 GGUF Path</span>
          <input
            type="text"
            value={settings.llama_model_path}
            onChange={(e) => setSettings({ ...settings, llama_model_path: e.target.value })}
            placeholder="C:\Models\Holo3.1-4B-Q8_0.gguf"
            className="w-full px-3 py-2 rounded-xl bg-[var(--bg-input)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[11px] focus:outline-none focus:border-[var(--accent-border)]"
          />
        </label>

        <label className="space-y-1 md:col-span-2">
          <span className="text-[var(--text-secondary)]">mmproj Vision File Path</span>
          <input
            type="text"
            value={settings.llama_mmproj_path}
            onChange={(e) => setSettings({ ...settings, llama_mmproj_path: e.target.value })}
            placeholder="C:\Models\mmproj-Holo3.1-4B-F16.gguf"
            className="w-full px-3 py-2 rounded-xl bg-[var(--bg-input)] border border-[var(--border-subtle)] text-[var(--text-primary)] font-mono text-[11px] focus:outline-none focus:border-[var(--accent-border)]"
          />
        </label>

        <label className="space-y-1">
          <span className="text-[var(--text-secondary)]">Loopback Port</span>
          <input
            type="number"
            min={1024}
            max={65535}
            value={settings.llama_port}
            onChange={(e) =>
              setSettings({ ...settings, llama_port: Number(e.target.value) || 8080 })
            }
            className="w-full px-3 py-2 rounded-xl bg-[var(--bg-input)] border border-[var(--border-subtle)] text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-border)]"
          />
        </label>

        <label className="space-y-1">
          <span className="text-[var(--text-secondary)]">Context Size</span>
          <input
            type="number"
            min={2048}
            max={65536}
            step={1024}
            value={settings.llama_ctx_size}
            onChange={(e) =>
              setSettings({ ...settings, llama_ctx_size: Number(e.target.value) || 8192 })
            }
            className="w-full px-3 py-2 rounded-xl bg-[var(--bg-input)] border border-[var(--border-subtle)] text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent-border)]"
          />
        </label>
      </div>

      <div className="flex flex-wrap items-center gap-2 pt-1">
        <button
          onClick={() => void handleLifecycle('start_llama_server')}
          disabled={serverBusy}
          className="px-3 py-1.5 rounded-xl bg-emerald-600/20 hover:bg-emerald-600/30 border border-emerald-500/40 text-emerald-200 text-xs font-medium flex items-center gap-1.5"
        >
          {serverBusy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Play className="w-3.5 h-3.5" />}
          Start
        </button>
        <button
          onClick={() => void handleLifecycle('restart_llama_server')}
          disabled={serverBusy}
          className="px-3 py-1.5 rounded-xl bg-amber-600/20 hover:bg-amber-600/30 border border-amber-500/40 text-amber-200 text-xs font-medium flex items-center gap-1.5"
        >
          <RotateCw className="w-3.5 h-3.5" />
          Restart
        </button>
        <button
          onClick={() => void handleLifecycle('stop_llama_server')}
          disabled={serverBusy}
          className="px-3 py-1.5 rounded-xl bg-rose-600/20 hover:bg-rose-600/30 border border-rose-500/40 text-rose-200 text-xs font-medium flex items-center gap-1.5"
        >
          <Square className="w-3.5 h-3.5" />
          Stop
        </button>
        <button
          onClick={() => void handleTest()}
          disabled={testing}
          className="px-3 py-1.5 rounded-xl bg-[var(--accent-soft)] hover:bg-[var(--accent-soft)] border border-[var(--accent-border)]/40 text-[var(--accent)] text-xs font-medium flex items-center gap-1.5"
        >
          {testing ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : null}
          Test Local Server
        </button>
        {status && (
          <span className="text-[11px] font-mono text-[var(--text-secondary)]">
            {status.healthy ? `● healthy (PID ${status.pid ?? 'ext'})` : status.running ? '◐ starting' : '○ stopped'}
          </span>
        )}
        {status?.last_error && !testResult && (
          <div className="w-full text-xs text-[var(--error)] bg-[var(--error-soft)] border border-[var(--error-border)] rounded-[var(--radius-sm)] px-3 py-2">
            Last server error: {status.last_error}
          </div>
        )}
        {testResult && (
          <span
            className={`text-xs flex items-center gap-1 ${
              testResult.ok ? 'text-emerald-400' : 'text-rose-400'
            }`}
          >
            {testResult.ok ? (
              <CheckCircle2 className="w-3.5 h-3.5" />
            ) : (
              <AlertCircle className="w-3.5 h-3.5" />
            )}
            {testResult.msg}
          </span>
        )}
      </div>
    </section>
  );
};
