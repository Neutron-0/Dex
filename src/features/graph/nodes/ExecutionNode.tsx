// React Flow Custom Node for Execution Topology

import React, { memo } from 'react';
import { Handle, Position, NodeProps } from '@xyflow/react';
import { ExecutionNodeItem, useGraphStore } from '../../../stores/graphStore';
import { CheckCircle2, Clock, AlertCircle, Loader2, Zap, Terminal, Globe, HardDrive, Eye, Database } from 'lucide-react';

export const ExecutionNode: React.FC<NodeProps<ExecutionNodeItem>> = memo(({ data, selected }) => {
  const selectNode = useGraphStore((s) => s.selectNode);

  const getIcon = () => {
    switch (data.kind) {
      case 'input':
        return <Zap className="w-3.5 h-3.5 text-[var(--accent)]" />;
      case 'tool':
        if (data.toolName?.includes('screen')) return <Eye className="w-3.5 h-3.5 text-amber-400" />;
        if (data.toolName?.includes('file') || data.toolName?.includes('dir')) return <HardDrive className="w-3.5 h-3.5 text-blue-400" />;
        if (data.toolName?.includes('web') || data.toolName?.includes('url')) return <Globe className="w-3.5 h-3.5 text-cyan-400" />;
        if (data.toolName?.includes('mem')) return <Database className="w-3.5 h-3.5 text-emerald-400" />;
        return <Terminal className="w-3.5 h-3.5 text-[var(--accent)]" />;
      case 'result':
        return <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400" />;
      case 'error':
        return <AlertCircle className="w-3.5 h-3.5 text-rose-400" />;
      default:
        return <Clock className="w-3.5 h-3.5 text-gray-400" />;
    }
  };

  const getStatusBadge = () => {
    switch (data.status) {
      case 'executing':
        return (
          <span className="flex items-center gap-1 text-[10px] text-[var(--accent)] bg-[var(--accent-soft)] px-1.5 py-0.5 rounded-full border border-[var(--accent-border)] animate-pulse">
            <Loader2 className="w-2.5 h-2.5 animate-spin text-[var(--accent)]" />
            running
          </span>
        );
      case 'success':
        return (
          <span className="flex items-center gap-1 text-[10px] text-emerald-300 bg-emerald-950/60 px-1.5 py-0.5 rounded-full border border-emerald-500/40">
            <CheckCircle2 className="w-2.5 h-2.5 text-emerald-400" />
            success
          </span>
        );
      case 'failed':
        return (
          <span className="flex items-center gap-1 text-[10px] text-rose-300 bg-rose-950/60 px-1.5 py-0.5 rounded-full border border-rose-500/40">
            <AlertCircle className="w-2.5 h-2.5 text-rose-400" />
            failed
          </span>
        );
      case 'waiting_approval':
        return (
          <span className="flex items-center gap-1 text-[10px] text-amber-300 bg-amber-950/60 px-1.5 py-0.5 rounded-full border border-amber-500/40">
            approval required
          </span>
        );
      case 'cancelled':
        return (
          <span className="flex items-center gap-1 text-[10px] text-gray-300 bg-gray-900/70 px-1.5 py-0.5 rounded-full border border-gray-600/50">
            cancelled
          </span>
        );
      case 'skipped':
        return (
          <span className="flex items-center gap-1 text-[10px] text-gray-400 bg-gray-900/60 px-1.5 py-0.5 rounded-full border border-gray-700/40">
            skipped
          </span>
        );
      default:
        return (
          <span className="text-[10px] text-gray-400 bg-gray-900/60 px-1.5 py-0.5 rounded-full border border-gray-700/40">
            pending
          </span>
        );
    }
  };

  const isSelected = selected;
  const isExecuting = data.status === 'executing';

  return (
    <div
      onClick={() => selectNode(data.id)}
      className={`relative min-w-[240px] max-w-[280px] rounded-xl p-3 bg-[var(--bg-elevated)] border transition-all duration-200 cursor-pointer shadow-xl ${
        isExecuting
          ? 'border-[var(--accent-border)] shadow-[var(--accent)] ring-1 ring-[var(--accent)]'
          : isSelected
          ? 'border-[var(--accent-border)] ring-2 ring-[var(--accent)]'
          : 'border-[var(--border-subtle)] hover:border-[var(--border-subtle)]'
      }`}
    >
      <Handle type="target" position={Position.Top} className="!w-2 !h-2 !bg-[var(--accent-soft)] !border-[var(--border-subtle)]" />

      {/* Header */}
      <div className="flex items-center justify-between gap-2 mb-1.5">
        <div className="flex items-center gap-1.5 overflow-hidden">
          <div className="p-1 rounded-md bg-[var(--bg-elevated)] border border-[var(--border-subtle)]">{getIcon()}</div>
          <span className="text-xs font-semibold text-gray-200 truncate">
            {data.toolName ? data.toolName : data.kind.toUpperCase()}
          </span>
        </div>
        {getStatusBadge()}
      </div>

      {/* Body / Intent */}
      <p className="text-xs text-gray-300 line-clamp-2 leading-relaxed">{data.intent || data.label}</p>

      {/* Footer / Duration */}
      {data.durationMs && (
        <div className="mt-2 pt-1.5 border-t border-[var(--border-subtle)] flex items-center justify-between text-[10px] text-gray-400">
          <span>Duration</span>
          <span className="font-mono">{data.durationMs}ms</span>
        </div>
      )}

      <Handle type="source" position={Position.Bottom} className="!w-2 !h-2 !bg-[var(--accent-soft)] !border-[var(--border-subtle)]" />
    </div>
  );
});
