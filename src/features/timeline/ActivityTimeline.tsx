// Unified Activity View
// Combines human-readable assistant activity with past task runs.

import React, { useEffect, useState } from 'react';
import {
  Activity,
  AlertCircle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  Info,
  RefreshCw,
  Trash2,
} from 'lucide-react';
import { useTimelineStore } from '../../stores/timelineStore';
import { HistoryView } from '../history/HistoryView';
import { Badge, Button, EmptyState, ErrorBanner, SectionHeading } from '../../components/ui';

export const ActivityTimeline: React.FC = () => {
  const { activities, isLoading, error, fetchSnapshot, clearTimeline } = useTimelineStore();
  const [viewMode, setViewMode] = useState<'feed' | 'runs'>('feed');
  const [expandedId, setExpandedId] = useState<string | null>(null);

  useEffect(() => {
    void fetchSnapshot();
  }, [fetchSnapshot]);

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-4xl mx-auto space-y-6">
        <SectionHeading
          title="Activity"
          description="Recent assistant events, voice actions, and completed task runs."
          action={
            <div className="flex items-center gap-2">
              <div className="inline-flex h-8 items-center rounded-[var(--radius-sm)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-0.5">
                <button
                  type="button"
                  onClick={() => setViewMode('feed')}
                  className={`h-full px-3 rounded-[4px] text-xs font-medium cursor-pointer transition-colors ${
                    viewMode === 'feed'
                      ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  Activity Feed
                </button>
                <button
                  type="button"
                  onClick={() => setViewMode('runs')}
                  className={`h-full px-3 rounded-[4px] text-xs font-medium cursor-pointer transition-colors ${
                    viewMode === 'runs'
                      ? 'bg-[var(--accent-soft)] text-[var(--accent)]'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  Task Runs
                </button>
              </div>
              {viewMode === 'feed' && (
                <>
                  <Button
                    size="sm"
                    variant="secondary"
                    className="h-8"
                    leftIcon={<RefreshCw className={`w-3.5 h-3.5 ${isLoading ? 'animate-spin' : ''}`} />}
                    onClick={() => void fetchSnapshot()}
                  >
                    Refresh
                  </Button>
                  {activities.length > 0 && (
                    <Button
                      size="sm"
                      variant="danger"
                      className="h-8"
                      leftIcon={<Trash2 className="w-3.5 h-3.5" />}
                      onClick={() => void clearTimeline()}
                    >
                      Clear
                    </Button>
                  )}
                </>
              )}
            </div>
          }
        />

        {viewMode === 'runs' ? (
          <HistoryView />
        ) : (
          <>
            {error && <ErrorBanner message={error} />}

            {isLoading && activities.length === 0 ? (
              <p className="text-xs text-[var(--text-muted)]">Loading activity…</p>
            ) : activities.length === 0 ? (
              <EmptyState
                icon={<Activity className="w-5 h-5" />}
                title="No recent activity"
                description="When Dex runs tasks, completes dictation, or triggers automations, events appear here."
              />
            ) : (
              <div className="space-y-2">
                {activities.map((item) => {
                  const isExpanded = expandedId === item.id;
                  return (
                    <div
                      key={item.id}
                      className="rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] overflow-hidden"
                    >
                      <button
                        type="button"
                        onClick={() => setExpandedId(isExpanded ? null : item.id)}
                        className="w-full flex items-center justify-between gap-3 px-4 py-3 text-left hover:bg-[var(--bg-hover)]/40 transition-colors cursor-pointer"
                      >
                        <div className="flex items-start gap-3 min-w-0">
                          <span className="mt-0.5 shrink-0">
                            {item.severity === 'error' ? (
                              <AlertCircle className="w-4 h-4 text-[var(--error)]" />
                            ) : item.severity === 'success' ? (
                              <CheckCircle2 className="w-4 h-4 text-[var(--success)]" />
                            ) : (
                              <Info className="w-4 h-4 text-[var(--info)]" />
                            )}
                          </span>
                          <div className="min-w-0">
                            <div className="text-[13px] font-medium text-[var(--text-primary)] truncate">
                              {item.title}
                            </div>
                            {item.summary && (
                              <div className="text-xs text-[var(--text-secondary)] truncate mt-0.5">
                                {item.summary}
                              </div>
                            )}
                          </div>
                        </div>

                        <div className="flex items-center gap-2 shrink-0 text-[11px] text-[var(--text-muted)]">
                          {item.occurrences > 1 && <Badge tone="neutral">×{item.occurrences}</Badge>}
                          <span className="inline-flex items-center gap-1">
                            <Clock className="w-3 h-3" />
                            {new Date(item.timestamp_ms).toLocaleTimeString([], {
                              hour: '2-digit',
                              minute: '2-digit',
                            })}
                          </span>
                          {isExpanded ? (
                            <ChevronDown className="w-3.5 h-3.5" />
                          ) : (
                            <ChevronRight className="w-3.5 h-3.5" />
                          )}
                        </div>
                      </button>

                      {isExpanded && (
                        <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] bg-[var(--bg-app)]/50 text-xs text-[var(--text-secondary)] space-y-1">
                          <div>
                            <span className="text-[var(--text-muted)]">Source:</span>{' '}
                            <span className="font-mono">{item.source}</span>
                          </div>
                          <div>
                            <span className="text-[var(--text-muted)]">Status:</span>{' '}
                            <span>{item.status}</span>
                          </div>
                          <div>
                            <span className="text-[var(--text-muted)]">Recorded:</span>{' '}
                            <span>{new Date(item.timestamp_ms).toLocaleString()}</span>
                          </div>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
};
