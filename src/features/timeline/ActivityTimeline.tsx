import React, { useEffect } from 'react';
import { useTimelineStore } from '../../stores/timelineStore';
import {
  Clock,
  CheckCircle2,
  AlertTriangle,
  XCircle,
  Play,
  RotateCcw,
  Trash2,
  Layers,
  Sparkles,
} from 'lucide-react';
import type { ActivityItem, ActivitySeverity, ActivityStatus } from '../../types/activity';

export const ActivityTimeline: React.FC = () => {
  const { activities, isLoading, error, fetchSnapshot, clearTimeline } = useTimelineStore();

  useEffect(() => {
    void fetchSnapshot();
  }, [fetchSnapshot]);

  const getStatusIcon = (status: ActivityStatus, severity: ActivitySeverity) => {
    switch (status) {
      case 'started':
        return <Play className="w-4 h-4 text-cyan-400" />;
      case 'completed':
        return <CheckCircle2 className="w-4 h-4 text-emerald-400" />;
      case 'failed':
        return <XCircle className="w-4 h-4 text-rose-400" />;
      case 'waiting_approval':
        return <AlertTriangle className="w-4 h-4 text-amber-400 animate-pulse" />;
      case 'cancelled':
        return <RotateCcw className="w-4 h-4 text-gray-400" />;
      default:
        if (severity === 'error' || severity === 'critical') {
          return <XCircle className="w-4 h-4 text-rose-400" />;
        }
        return <Sparkles className="w-4 h-4 text-violet-400" />;
    }
  };

  const getSeverityBadge = (severity: ActivitySeverity) => {
    switch (severity) {
      case 'critical':
        return 'bg-rose-500/20 text-rose-300 border-rose-500/40';
      case 'error':
        return 'bg-rose-500/10 text-rose-400 border-rose-500/30';
      case 'warning':
        return 'bg-amber-500/10 text-amber-400 border-amber-500/30';
      case 'success':
        return 'bg-emerald-500/10 text-emerald-400 border-emerald-500/30';
      default:
        return 'bg-neutral-800 text-neutral-400 border-neutral-700';
    }
  };

  const formatTime = (timestampMs: number) => {
    const d = new Date(timestampMs);
    return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
  };

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200">
      {/* Header */}
      <div className="px-6 py-4 border-b border-[#1e2030] flex items-center justify-between bg-[#11121c]">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-xl bg-violet-500/10 border border-violet-500/30 flex items-center justify-center text-violet-400">
            <Clock className="w-4 h-4" />
          </div>
          <div>
            <h1 className="text-sm font-semibold text-gray-100">Activity Timeline</h1>
            <p className="text-[11px] text-gray-400">
              Chronological stream of normalized milestones and system events
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => void fetchSnapshot()}
            disabled={isLoading}
            className="p-2 rounded-xl bg-[#181928] hover:bg-[#23263b] text-gray-400 hover:text-gray-200 border border-[#2c2f48] text-xs transition-colors"
            title="Refresh Timeline"
          >
            <RotateCcw className={`w-3.5 h-3.5 ${isLoading ? 'animate-spin' : ''}`} />
          </button>
          <button
            onClick={() => void clearTimeline()}
            disabled={activities.length === 0}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-[#181928] hover:bg-rose-500/20 text-gray-400 hover:text-rose-300 border border-[#2c2f48] hover:border-rose-500/40 text-xs transition-colors disabled:opacity-40"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Clear
          </button>
        </div>
      </div>

      {/* Content */}
      <div className="flex-1 overflow-y-auto p-6 space-y-3">
        {error && (
          <div className="p-4 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 text-xs">
            {error}
          </div>
        )}

        {activities.length === 0 && !isLoading ? (
          <div className="flex flex-col items-center justify-center h-64 text-center text-gray-500">
            <Layers className="w-8 h-8 mb-2 opacity-40 text-violet-400" />
            <p className="text-xs font-medium text-gray-400">No activities recorded yet</p>
            <p className="text-[11px] max-w-xs mt-0.5">
              Meaningful milestones from tasks and voice commands will appear here chronologically.
            </p>
          </div>
        ) : (
          activities.map((item: ActivityItem) => (
            <div
              key={item.id}
              className="flex items-start gap-3.5 p-4 rounded-2xl bg-[#151622] border border-[#24263a] hover:border-[#353852] transition-colors group"
            >
              <div className="w-8 h-8 rounded-xl bg-[#1c1e2d] border border-[#2c2f45] flex items-center justify-center shrink-0 mt-0.5">
                {getStatusIcon(item.status, item.severity)}
              </div>

              <div className="flex-1 min-w-0">
                <div className="flex items-center justify-between gap-2 mb-1">
                  <div className="flex items-center gap-2 min-w-0">
                    <h2 className="text-xs font-semibold text-gray-200 truncate">{item.title}</h2>
                    {item.occurrences > 1 && (
                      <span className="px-1.5 py-0.5 rounded-md bg-violet-500/20 text-violet-300 border border-violet-500/30 text-[10px] font-mono font-medium">
                        x{item.occurrences}
                      </span>
                    )}
                  </div>
                  <span className="text-[10px] font-mono text-gray-500 shrink-0">
                    {formatTime(item.timestamp_ms)}
                  </span>
                </div>

                <p className="text-xs text-gray-400 leading-relaxed break-words">{item.summary}</p>

                <div className="flex items-center gap-2 mt-2 text-[10px]">
                  <span
                    className={`px-2 py-0.5 rounded-md border font-medium uppercase tracking-wider ${getSeverityBadge(
                      item.severity
                    )}`}
                  >
                    {item.severity}
                  </span>
                  <span className="px-2 py-0.5 rounded-md bg-[#181928] text-gray-400 border border-[#2c2f48]">
                    {item.source.replace('_', ' ')}
                  </span>
                  {item.correlation.execution_id && (
                    <span className="font-mono text-gray-500 text-[9px] truncate max-w-[140px]">
                      id: {item.correlation.execution_id.slice(0, 8)}...
                    </span>
                  )}
                </div>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
