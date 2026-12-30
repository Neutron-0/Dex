// Automations View (Routines & Scheduled Tasks)
// User-friendly presentation of routines, voice triggers, and recurring tasks.

import React, { useCallback, useEffect, useState } from 'react';
import { CalendarClock, Pause, Play, Plus, Sparkles, Trash2 } from 'lucide-react';
import { safeInvoke } from '../../services/tauriBridge';
import {
  Badge,
  Button,
  EmptyState,
  ErrorBanner,
  IconButton,
  Input,
  SectionHeading,
  Select,
} from '../../components/ui';

export interface RoutineItem {
  id: string;
  name: string;
  trigger_type: string;
  trigger_value: string;
  goal: string;
  run_count: number;
  created_at_ms: number;
}

export interface ScheduledTaskItem {
  id: string;
  name: string;
  goal: string;
  interval_secs: number;
  enabled: boolean;
  last_run_ms: number | null;
  next_run_ms: number;
  created_at_ms: number;
}

function formatFrequency(secs: number): string {
  if (secs < 60) return `Every ${secs}s`;
  const mins = Math.round(secs / 60);
  if (mins < 60) return `Every ${mins} min${mins === 1 ? '' : 's'}`;
  const hrs = Math.round(mins / 60);
  if (hrs < 24) return `Every ${hrs} hour${hrs === 1 ? '' : 's'}`;
  const days = Math.round(hrs / 24);
  return `Every ${days} day${days === 1 ? '' : 's'}`;
}

export const SchedulerView: React.FC = () => {
  const [tasks, setTasks] = useState<ScheduledTaskItem[]>([]);
  const [routines, setRoutines] = useState<RoutineItem[]>([]);
  const [showNewSchedule, setShowNewSchedule] = useState(false);
  const [showNewRoutine, setShowNewRoutine] = useState(false);

  const [name, setName] = useState('');
  const [goal, setGoal] = useState('');
  const [intervalMins, setIntervalMins] = useState(60);

  const [rName, setRName] = useState('');
  const [rTriggerType, setRTriggerType] = useState<'manual' | 'phrase' | 'startup'>('manual');
  const [rTriggerValue, setRTriggerValue] = useState('');
  const [rGoal, setRGoal] = useState('');

  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const refresh = useCallback(async () => {
    try {
      const [list, rList] = await Promise.all([
        safeInvoke<ScheduledTaskItem[]>('list_scheduled_tasks'),
        safeInvoke<RoutineItem[]>('list_routines'),
      ]);
      setTasks(list || []);
      setRoutines(rList || []);
      setError(null);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleSaveRoutine = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!rName.trim() || !rGoal.trim()) return;
    try {
      const saved = await safeInvoke<RoutineItem>('save_routine', {
        id: null,
        name: rName.trim(),
        triggerType: rTriggerType,
        triggerValue: rTriggerValue.trim(),
        goal: rGoal.trim(),
      });
      setRoutines((prev) => [...prev.filter((r) => r.id !== saved.id), saved]);
      setRName('');
      setRTriggerValue('');
      setRGoal('');
      setShowNewRoutine(false);
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleDeleteRoutine = async (id: string) => {
    try {
      await safeInvoke<boolean>('delete_routine', { id });
      setRoutines((prev) => prev.filter((r) => r.id !== id));
    } catch (e) {
      setError(String(e));
    }
  };

  const handleRunRoutine = async (id: string) => {
    try {
      await safeInvoke<string>('run_routine', { id });
      void refresh();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleCreateSchedule = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !goal.trim()) return;
    try {
      const created = await safeInvoke<ScheduledTaskItem>('create_scheduled_task', {
        name: name.trim(),
        goal: goal.trim(),
        intervalSecs: Math.max(1, intervalMins) * 60,
      });
      setTasks((prev) => [...prev, created]);
      setName('');
      setGoal('');
      setShowNewSchedule(false);
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleToggle = async (task: ScheduledTaskItem) => {
    try {
      const updated = await safeInvoke<ScheduledTaskItem>('toggle_scheduled_task', {
        id: task.id,
        enabled: !task.enabled,
      });
      setTasks((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
    } catch (e) {
      setError(String(e));
    }
  };

  const handleDeleteTask = async (id: string) => {
    try {
      await safeInvoke<boolean>('delete_scheduled_task', { id });
      setTasks((prev) => prev.filter((t) => t.id !== id));
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="h-full overflow-y-auto px-6 py-6">
      <div className="max-w-4xl mx-auto space-y-8">
        <SectionHeading
          title="Automations"
          description="Create one-click routines, voice-triggered workflows, and recurring scheduled tasks."
          action={
            <div className="flex items-center gap-2">
              <Button
                variant="primary"
                size="sm"
                leftIcon={<Plus className="w-3.5 h-3.5" />}
                onClick={() => setShowNewRoutine((v) => !v)}
              >
                New Routine
              </Button>
              <Button
                variant="secondary"
                size="sm"
                leftIcon={<Plus className="w-3.5 h-3.5" />}
                onClick={() => setShowNewSchedule((v) => !v)}
              >
                New Schedule
              </Button>
            </div>
          }
        />

        {error && <ErrorBanner message={error} onDismiss={() => setError(null)} />}

        {showNewRoutine && (
          <form
            onSubmit={handleSaveRoutine}
            className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3"
          >
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">Create Routine</h3>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <Input
                label="Routine name"
                placeholder="Morning Workspace"
                value={rName}
                onChange={(e) => setRName(e.target.value)}
                required
              />
              <Select
                label="Trigger"
                value={rTriggerType}
                onChange={(e) => setRTriggerType(e.target.value as 'manual' | 'phrase' | 'startup')}
              >
                <option value="manual">Run manually</option>
                <option value="phrase">When I say a phrase</option>
                <option value="startup">When Dex starts</option>
              </Select>
            </div>
            {rTriggerType === 'phrase' && (
              <Input
                label="Trigger phrase"
                placeholder="e.g. Start my morning"
                value={rTriggerValue}
                onChange={(e) => setRTriggerValue(e.target.value)}
              />
            )}
            <Input
              label="What should Dex do?"
              placeholder="Open my notes, check system health, and summarize today's tasks"
              value={rGoal}
              onChange={(e) => setRGoal(e.target.value)}
              required
            />
            <div className="flex justify-end gap-2">
              <Button variant="ghost" size="sm" onClick={() => setShowNewRoutine(false)}>
                Cancel
              </Button>
              <Button type="submit" variant="primary" size="sm">
                Save Routine
              </Button>
            </div>
          </form>
        )}

        {showNewSchedule && (
          <form
            onSubmit={handleCreateSchedule}
            className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3"
          >
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              Create Scheduled Task
            </h3>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <Input
                label="Task name"
                placeholder="Hourly System Check"
                value={name}
                onChange={(e) => setName(e.target.value)}
                required
              />
              <Input
                label="Repeat every (minutes)"
                type="number"
                min={1}
                value={intervalMins}
                onChange={(e) => setIntervalMins(Number(e.target.value) || 60)}
                required
              />
            </div>
            <Input
              label="What should Dex do?"
              placeholder="Check disk space and alert me if below 15 GB"
              value={goal}
              onChange={(e) => setGoal(e.target.value)}
              required
            />
            <div className="flex justify-end gap-2">
              <Button variant="ghost" size="sm" onClick={() => setShowNewSchedule(false)}>
                Cancel
              </Button>
              <Button type="submit" variant="primary" size="sm">
                Create Schedule
              </Button>
            </div>
          </form>
        )}

        {/* Routines */}
        <section className="space-y-3">
          <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-[var(--accent)]" />
            Routines ({routines.length})
          </h3>
          {loading ? (
            <p className="text-xs text-[var(--text-muted)]">Loading automations…</p>
          ) : routines.length === 0 ? (
            <EmptyState
              icon={<Sparkles className="w-5 h-5" />}
              title="No routines yet"
              description="Save multi-step tasks as routines you can run with one click or a voice phrase."
              action={
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => {
                    setRName('Morning Check-in');
                    setRTriggerType('manual');
                    setRGoal('Check system health and list open windows');
                    setShowNewRoutine(true);
                  }}
                >
                  Use "Morning Check-in" template
                </Button>
              }
            />
          ) : (
            <div className="space-y-2">
              {routines.map((r) => (
                <div
                  key={r.id}
                  className="flex items-center justify-between gap-4 p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)]"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-[14px] font-medium text-[var(--text-primary)] truncate">
                        {r.name}
                      </span>
                      <Badge tone="neutral">
                        {r.trigger_type === 'phrase'
                          ? `Phrase: "${r.trigger_value}"`
                          : r.trigger_type === 'startup'
                            ? 'On startup'
                            : 'Manual'}
                      </Badge>
                    </div>
                    <p className="text-xs text-[var(--text-secondary)] mt-1 truncate">{r.goal}</p>
                    <p className="text-[11px] text-[var(--text-muted)] mt-1">
                      Ran {r.run_count} time{r.run_count === 1 ? '' : 's'}
                    </p>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <Button
                      size="sm"
                      variant="secondary"
                      leftIcon={<Play className="w-3.5 h-3.5" />}
                      onClick={() => void handleRunRoutine(r.id)}
                    >
                      Run
                    </Button>
                    <IconButton
                      aria-label={`Delete routine ${r.name}`}
                      size="sm"
                      onClick={() => void handleDeleteRoutine(r.id)}
                    >
                      <Trash2 className="w-3.5 h-3.5 text-[var(--error)]" />
                    </IconButton>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>

        {/* Scheduled Tasks */}
        <section className="space-y-3">
          <h3 className="text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2">
            <CalendarClock className="w-4 h-4 text-[var(--accent)]" />
            Scheduled Tasks ({tasks.length})
          </h3>
          {tasks.length === 0 ? (
            <EmptyState
              icon={<CalendarClock className="w-5 h-5" />}
              title="No scheduled tasks"
              description="Schedule recurring check-ins or background tasks to run automatically."
              action={
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => {
                    setName('Hourly System Check');
                    setIntervalMins(60);
                    setGoal('Check CPU, memory, and disk space');
                    setShowNewSchedule(true);
                  }}
                >
                  Use "Hourly System Check" template
                </Button>
              }
            />
          ) : (
            <div className="space-y-2">
              {tasks.map((t) => (
                <div
                  key={t.id}
                  className="flex items-center justify-between gap-4 p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)]"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-[14px] font-medium text-[var(--text-primary)] truncate">
                        {t.name}
                      </span>
                      <Badge tone={t.enabled ? 'success' : 'neutral'}>
                        {t.enabled ? 'Active' : 'Paused'}
                      </Badge>
                      <Badge tone="accent">{formatFrequency(t.interval_secs)}</Badge>
                    </div>
                    <p className="text-xs text-[var(--text-secondary)] mt-1 truncate">{t.goal}</p>
                    <p className="text-[11px] text-[var(--text-muted)] mt-1">
                      {t.last_run_ms
                        ? `Last ran ${new Date(t.last_run_ms).toLocaleString()}`
                        : 'Never run yet'}
                      {t.enabled && t.next_run_ms
                        ? ` · Next: ${new Date(t.next_run_ms).toLocaleString()}`
                        : ''}
                    </p>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <Button
                      size="sm"
                      variant="secondary"
                      leftIcon={t.enabled ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
                      onClick={() => void handleToggle(t)}
                    >
                      {t.enabled ? 'Pause' : 'Resume'}
                    </Button>
                    <IconButton
                      aria-label={`Delete task ${t.name}`}
                      size="sm"
                      onClick={() => void handleDeleteTask(t.id)}
                    >
                      <Trash2 className="w-3.5 h-3.5 text-[var(--error)]" />
                    </IconButton>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
