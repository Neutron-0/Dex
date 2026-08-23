// Node Detail & Execution Payload Inspector Drawer

import React from 'react';
import { useGraphStore } from '../../stores/graphStore';
import { X, Clock, Terminal, CheckCircle2, AlertCircle, Sparkles } from 'lucide-react';

export const InspectorDrawer: React.FC = () => {
  const { nodes, selectedNodeId, isInspectorOpen, setInspectorOpen } = useGraphStore();
  const node = nodes.find((n) => n.id === selectedNodeId);

  if (!isInspectorOpen || !node) return null;

  const data = node.data;

  return (
    <div className="absolute top-4 right-4 bottom-4 w-96 bg-[#11121a]/95 backdrop-blur-xl border border-[#26283b] rounded-2xl shadow-2xl z-30 flex flex-col overflow-hidden animate-in slide-in-from-right duration-200">
      {/* Header */}
      <div className="p-4 border-b border-[#26283b] flex items-center justify-between">
        <div className="flex items-center gap-2">
          <div className="p-1.5 rounded-lg bg-violet-950/60 border border-violet-500/30 text-violet-400">
            <Sparkles className="w-4 h-4" />
          </div>
          <div>
            <h3 className="text-sm font-semibold text-gray-100">Step Inspector</h3>
            <p className="text-[11px] text-gray-400 font-mono">{node.id}</p>
          </div>
        </div>
        <button
          onClick={() => setInspectorOpen(false)}
          className="p-1.5 rounded-lg text-gray-400 hover:text-gray-200 hover:bg-[#1f2130] transition-colors"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Content */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4 text-xs">
        {/* Status */}
        <div className="bg-[#171824] rounded-xl p-3 border border-[#2b2d42]">
          <div className="flex items-center justify-between">
            <span className="text-gray-400">Status</span>
            <span className="capitalize font-medium text-violet-300">{data.status}</span>
          </div>
          {data.durationMs && (
            <div className="flex items-center justify-between mt-2 pt-2 border-t border-[#232536] text-gray-400">
              <span>Duration</span>
              <span className="font-mono text-gray-200">{data.durationMs}ms</span>
            </div>
          )}
        </div>

        {/* Intent */}
        <div>
          <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
            Goal / Intent
          </label>
          <div className="p-3 rounded-xl bg-[#171824] border border-[#2b2d42] text-gray-200 leading-relaxed">
            {data.intent || data.label}
          </div>
        </div>

        {/* Thought Process */}
        {data.thought && (
          <div>
            <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
              Agent Thought
            </label>
            <div className="p-3 rounded-xl bg-violet-950/20 border border-violet-900/40 text-violet-200 leading-relaxed italic">
              "{data.thought}"
            </div>
          </div>
        )}

        {/* Tool Call */}
        {data.toolName && (
          <div>
            <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
              Tool Action
            </label>
            <div className="p-3 rounded-xl bg-[#171824] border border-[#2b2d42] flex items-center gap-2">
              <Terminal className="w-4 h-4 text-violet-400" />
              <span className="font-mono font-medium text-violet-300">{data.toolName}</span>
            </div>
          </div>
        )}

        {/* Observation / Output */}
        {data.observationSummary && (
          <div>
            <label className="text-[11px] font-medium text-gray-400 uppercase tracking-wider block mb-1">
              Observation / Result
            </label>
            <pre className="p-3 rounded-xl bg-[#0d0e15] border border-[#232536] text-emerald-300 font-mono text-[11px] whitespace-pre-wrap break-all max-h-60 overflow-y-auto leading-relaxed">
              {data.observationSummary}
            </pre>
          </div>
        )}
      </div>
    </div>
  );
};
