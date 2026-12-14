// Model Management & Local AI Engines View (Phase 9)

import React, { useEffect, useState } from 'react';
import {
  Cpu,
  Download,
  CheckCircle2,
  RefreshCw,
  Zap,
  Mic,
  Eye,
  Layers,
  HardDrive,
  Flame,
  XCircle,
} from 'lucide-react';
import { useModelStore } from '../../stores/modelStore';
import type { ModelCategory } from '../../types/models';

export const ModelManagementView: React.FC = () => {
  const {
    models,
    isLoading,
    error,
    downloadProgress,
    fetchModels,
    setActiveModel,
    downloadModel,
    cancelDownload,
    warmupModel,
  } = useModelStore();

  const [selectedCategory, setSelectedCategory] = useState<string>('all');
  const [warmupStatus, setWarmupStatus] = useState<Record<string, string>>({});

  useEffect(() => {
    void fetchModels();
  }, [fetchModels]);

  const filteredModels = models.filter((m) => {
    if (selectedCategory === 'all') return true;
    return m.category === selectedCategory;
  });

  const handleWarmup = async (modelId: string) => {
    try {
      const result = await warmupModel(modelId);
      setWarmupStatus((prev) => ({ ...prev, [modelId]: result }));
    } catch (err: unknown) {
      setWarmupStatus((prev) => ({ ...prev, [modelId]: `Error: ${String(err)}` }));
    }
  };

  const getCategoryIcon = (category: ModelCategory) => {
    switch (category) {
      case 'asr':
        return <Mic className="w-4 h-4 text-cyan-400" />;
      case 'vision':
        return <Eye className="w-4 h-4 text-violet-400" />;
      case 'llm':
        return <Cpu className="w-4 h-4 text-emerald-400" />;
      default:
        return <Layers className="w-4 h-4 text-amber-400" />;
    }
  };

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200 p-6 space-y-6 overflow-y-auto">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-base font-bold text-gray-100 flex items-center gap-2">
            <Cpu className="w-5 h-5 text-violet-400" />
            <span>Local Model Catalog & Inference Engines</span>
          </h2>
          <p className="text-xs text-gray-400 mt-1">
            Manage local offline speech recognition (Vosk, Whisper) and on-device multimodal models.
          </p>
        </div>

        <button
          onClick={() => void fetchModels()}
          disabled={isLoading}
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[#1c1d2e] hover:bg-[#272940] text-gray-300 text-xs font-medium border border-[#2c2f48] transition-colors"
        >
          <RefreshCw className={`w-3.5 h-3.5 text-violet-400 ${isLoading ? 'animate-spin' : ''}`} />
          <span>Refresh Catalog</span>
        </button>
      </div>

      {/* Failure banner: model fetch/download/activation errors must be visible */}
      {error && (
        <p className="text-[11px] text-rose-300 bg-rose-500/10 border border-rose-500/30 rounded-xl px-3 py-2">
          Local model operation failed: {error}
        </p>
      )}
      {/* Category Navigation Pills */}
      <div className="flex items-center gap-2 border-b border-[#1e2030] pb-3 text-xs">
        {['all', 'asr', 'vision', 'llm'].map((cat) => (
          <button
            key={cat}
            onClick={() => setSelectedCategory(cat)}
            className={`px-3 py-1.5 rounded-xl font-medium capitalize transition-colors ${
              selectedCategory === cat
                ? 'bg-violet-600/20 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            {cat === 'all' ? 'All Models' : cat === 'asr' ? 'Speech & Dictation (ASR)' : cat}
          </button>
        ))}
      </div>

      {/* Model Cards Grid */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4 max-w-5xl">
        {filteredModels.map((model) => {
          const isDownloading =
            model.status.status === 'downloading' ||
            (downloadProgress[model.id] !== undefined && downloadProgress[model.id] < 100);
          const isInstalled = model.status.status === 'installed';
          const progress = downloadProgress[model.id] || (isDownloading ? 50 : 0);

          return (
            <div
              key={model.id}
              className={`p-5 rounded-2xl bg-[#141522] border transition-all flex flex-col justify-between space-y-4 ${
                model.is_active
                  ? 'border-emerald-500/40 shadow-lg shadow-emerald-500/5'
                  : 'border-[#24263a]'
              }`}
            >
              <div className="space-y-3">
                {/* Header info */}
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-center gap-2">
                    {getCategoryIcon(model.category)}
                    <span className="font-bold text-gray-100 text-sm">{model.name}</span>
                  </div>

                  {model.is_active && (
                    <span className="text-[10px] px-2 py-0.5 rounded-md bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 flex items-center gap-1 font-semibold">
                      <CheckCircle2 className="w-3 h-3" />
                      Active Engine
                    </span>
                  )}
                </div>

                <p className="text-xs text-gray-400 leading-relaxed">{model.description}</p>

                <div className="flex items-center gap-3 text-[11px] text-gray-400">
                  <span className="flex items-center gap-1">
                    <HardDrive className="w-3 h-3 text-gray-500" />
                    Size: <b>{model.size_mb} MB</b>
                  </span>
                  <span className="font-mono text-gray-500">[{model.filename}]</span>
                </div>

                {/* Download Progress Bar */}
                {isDownloading && (
                  <div className="space-y-1.5 pt-1">
                    <div className="flex items-center justify-between text-[10px] text-violet-300 font-mono">
                      <span>Downloading model binaries...</span>
                      <span>{Math.round(progress)}%</span>
                    </div>
                    <div className="w-full h-1.5 rounded-full bg-[#1c1d2e] overflow-hidden">
                      <div
                        className="h-full bg-gradient-to-r from-violet-600 to-cyan-500 rounded-full transition-all duration-300"
                        style={{ width: `${progress}%` }}
                      />
                    </div>
                  </div>
                )}

                {/* Warmup feedback banner (errors render as errors, not success green) */}
                {warmupStatus[model.id] && (
                  <div
                    className={`p-2.5 rounded-xl border text-[11px] font-mono ${
                      warmupStatus[model.id].startsWith('Error:')
                        ? 'bg-rose-500/10 border-rose-500/30 text-rose-300'
                        : 'bg-[#1a1b2b] border-[#2c2f48] text-emerald-300'
                    }`}
                  >
                    {warmupStatus[model.id]}
                  </div>
                )}
              </div>

              {/* Action Buttons */}
              <div className="flex items-center gap-2 pt-2 border-t border-[#1e2030] text-xs">
                {isInstalled ? (
                  <>
                    {!model.is_active && (
                      <button
                        onClick={() => void setActiveModel(model.id)}
                        className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-white font-medium transition-colors"
                      >
                        <Zap className="w-3.5 h-3.5" />
                        <span>Set Active</span>
                      </button>
                    )}

                    <button
                      onClick={() => void handleWarmup(model.id)}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[#1c1d2e] hover:bg-[#272940] text-gray-300 font-medium border border-[#2c2f48] transition-colors"
                    >
                      <Flame className="w-3.5 h-3.5 text-amber-400" />
                      <span>Warm Up</span>
                    </button>
                  </>
                ) : isDownloading ? (
                  <button
                    onClick={() => void cancelDownload(model.id)}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-rose-600/20 hover:bg-rose-600/30 text-rose-300 font-medium border border-rose-500/30 transition-colors"
                  >
                    <XCircle className="w-3.5 h-3.5" />
                    <span>Cancel Download</span>
                  </button>
                ) : (
                  <button
                    onClick={() => void downloadModel(model.id)}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-white font-medium transition-colors"
                  >
                    <Download className="w-3.5 h-3.5" />
                    <span>Download Model</span>
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};
