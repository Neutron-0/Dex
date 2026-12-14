import React, { useRef, useState } from 'react';
import { Sparkles, Loader2, ShieldCheck, Check, AlertCircle } from 'lucide-react';
import { safeInvoke } from '../../services/tauriBridge';
import { AppSettings } from '../../types/settings';

interface LayaSettingsSectionProps {
  settings: AppSettings;
  onChange: (patch: Partial<AppSettings>) => void;
}

export const LayaSettingsSection: React.FC<LayaSettingsSectionProps> = ({ settings, onChange }) => {
  const [testingLaya, setTestingLaya] = useState(false);
  const [layaResult, setLayaResult] = useState<{ success: boolean; message: string } | null>(null);
  // Test sequence: editing the endpoint mid-test invalidates the result
  // (a success banner for the previous endpoint would be a false claim).
  const testSeqRef = useRef(0);
  const endpointRef = useRef(settings.laya_endpoint);
  endpointRef.current = settings.laya_endpoint;

  const handleTestLaya = async () => {
    const seq = ++testSeqRef.current;
    const endpointAtStart = endpointRef.current;
    setTestingLaya(true);
    setLayaResult(null);
    try {
      const res = await safeInvoke<string>('test_laya_connection', {
        endpoint: endpointAtStart,
      });
      if (seq !== testSeqRef.current || endpointRef.current !== endpointAtStart) return;
      setLayaResult({ success: true, message: res || 'Laya Decision Engine operational' });
    } catch (e) {
      if (seq !== testSeqRef.current || endpointRef.current !== endpointAtStart) return;
      setLayaResult({ success: false, message: String(e) });
    } finally {
      if (seq === testSeqRef.current) {
        setTestingLaya(false);
      }
    }
  };

  return (
    <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-4">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Sparkles className="w-4 h-4 text-emerald-400" />
          <div>
            <label className="text-xs font-semibold text-gray-200 block">Laya System 1 Decision Engine</label>
            <p className="text-[11px] text-gray-400">
              Non-autoregressive ModernBERT model for ultra-fast (20ms) intent routing and risk scoring.
            </p>
          </div>
        </div>
        <label className="relative inline-flex items-center cursor-pointer">
          <input
            type="checkbox"
            checked={settings.laya_enabled !== false}
            onChange={(e) => onChange({ laya_enabled: e.target.checked })}
            className="sr-only peer"
          />
          <div className="w-9 h-5 bg-[#1c1d2e] border border-[#2d2f47] peer-focus:outline-none rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-gray-400 peer-checked:after:bg-white after:border-gray-300 after:border after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:bg-emerald-600 peer-checked:border-emerald-500"></div>
        </label>
      </div>

      <div className="space-y-3 pt-1 border-t border-[#1e2030]">
        <div>
          <span className="text-[11px] text-gray-400 block mb-1">Decision Endpoint (Local / Sidecar)</span>
          <div className="flex gap-2">
            <input
              type="text"
              value={settings.laya_endpoint || 'http://127.0.0.1:8000/api/decide'}
              onChange={(e) => {
                testSeqRef.current += 1;
                setTestingLaya(false);
                setLayaResult(null);
                onChange({ laya_endpoint: e.target.value });
              }}
              placeholder="http://127.0.0.1:8000/api/decide"
              className="flex-1 px-3 py-2 rounded-xl bg-[#1c1d2e] border border-[#2d2f47] text-gray-200 font-mono text-xs focus:outline-none focus:border-emerald-500"
            />
            <button
              type="button"
              onClick={handleTestLaya}
              disabled={testingLaya}
              className="px-3 py-2 rounded-xl bg-[#1c1d2e] hover:bg-[#25283d] text-emerald-300 text-xs font-medium border border-emerald-500/30 transition-all flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              {testingLaya ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
              )}
              <span>Test Laya</span>
            </button>
          </div>
        </div>

        {layaResult && (
          <div
            className={`p-2.5 rounded-xl text-xs flex items-center gap-2 ${
              layaResult.success
                ? 'bg-emerald-950/30 border border-emerald-500/30 text-emerald-300'
                : 'bg-rose-950/30 border border-rose-500/30 text-rose-300'
            }`}
          >
            {layaResult.success ? <Check className="w-3.5 h-3.5" /> : <AlertCircle className="w-3.5 h-3.5" />}
            <span>{layaResult.message}</span>
          </div>
        )}

        <div>
          <div className="flex items-center justify-between text-[11px] text-gray-400 mb-1">
            <span>Confidence Threshold: {Math.round((settings.laya_confidence_threshold || 0.80) * 100)}%</span>
            <span className="text-[10px] text-gray-500">Determines fast deterministic dispatch vs ReAct fallback</span>
          </div>
          <input
            type="range"
            min="0.50"
            max="0.95"
            step="0.05"
            value={settings.laya_confidence_threshold || 0.80}
            onChange={(e) => onChange({ laya_confidence_threshold: parseFloat(e.target.value) })}
            className="w-full accent-emerald-500 bg-[#1c1d2e] h-1.5 rounded-lg appearance-none cursor-pointer"
          />
        </div>
      </div>
    </div>
  );
};
