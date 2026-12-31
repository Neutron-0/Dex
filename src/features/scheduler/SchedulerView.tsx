// Automations View — single list combining routines and scheduled tasks.

import React, { useCallback, useEffect, useState } from 'react';
import { CalendarClock, Pause, Play, Plus, Trash2, Zap } from 'lucide-react';
import { safeInvoke } from '../../services/tauriBridge';
import {
  Button,
  EmptyState,
  ErrorBanner,
  IconButton,
  Input,
  SectionHeading,
  Select,
  StatusDot,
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
  if (mins < 60) return `Every ${mins} min`;
  const hrs = Math.round(mins / 60);
  if (hrs < 24) return `Every ${hrs} hr`;
  return `Every ${Math.round(hrs / 24)} d`;
}

export const SchedulerView: React.FC = () => {
  const [tasks, setTasks] = useState<ScheduledTaskItem[]>([]);
  const [routines, setRoutines] = useState<RoutineItem[]>([]);
  const [showForm, setShowForm] = useState(false);

  const [kind, setKind] = useState<'routine' | 'schedule'>('routine');
  const [name, setName] = useState('');
  const [goal, setGoal] = useState('');
  const [triggerType, setTriggerType] = useState<'manual' | 'phrase' | 'startup'>('manual');
  const [triggerValue, setTriggerValue] = useState('');
  const [intervalMins, setIntervalMins] = useState(60);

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

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !goal.trim()) return;
    try {
      if (kind === 'routine') {
        const saved = await safeInvoke<RoutineItem>('save_routine', {
          id: null,
          name: name.trim(),
          triggerType,
          triggerValue: triggerValue.trim(),
          goal: goal.trim(),
        });
        setRoutines((prev) => [...prev.filter((r) => r.id !== saved.id), saved]);
      } else {
        const saved = await safeInvoke<ScheduledTaskItem>('create_scheduled_task', {
          name: name.trim(),
          goal: goal.trim(),
          intervalSecs: Math.max(60, Math.round(intervalMins * 60)),
        });
        setTasks((prev) => [...prev, saved]);
      }
      setName('');
      setGoal('');
      setTriggerValue('');
      setShowForm(false);
      setError(null);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleRunRoutine = async (id: string) => {
    try {
      await safeInvoke('run_routine', { id });
      await refresh();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleDeleteRoutine = async (id: string) => {
    try {
      await safeInvoke('delete_routine', { id });
      setRoutines((prev) => prev.filter((r) => r.id !== id));
    } catch (e) {
      setError(String(e));
    }
  };

  const handleToggleTask = async (task: ScheduledTaskItem) => {
    try {
      await safeInvoke('toggle_scheduled_task', { id: task.id, enabled: !task.enabled });
      setTasks((prev) =>
        prev.map((t) => (t.id === task.id ? { ...t, enabled: !t.enabled } : t))
      );
    } catch (e) {
      setError(String(e));
    }
  };

  const handleDeleteTask = async (id: string) => {
    try {
      await safeInvoke('delete_scheduled_task', { id });
      setTasks((prev) => prev.filter((t) => t.id !== id));
    } catch (e) {
      setError(String(e));
    }
  };

  const totalCount = routines.length + tasks.length;

  return (
    <div className="h-full overflow-y-auto px-6 py-4">
      <div className="max-w-4xl mx-auto space-y-4">
        <SectionHeading
          title="Automations"
          action={
            <Button
              variant="primary"
              size="sm"
              leftIcon={<Plus className="w-3.5 h-3.5" />}
              onClick={() => setShowForm((v) => !v)}
            >
              New automation
            </Button>
          }
        />

        {error && <ErrorBanner message={error} onDismiss={() => setError(null)} />}

        {showForm && (
          <form
            onSubmit={handleSave}
            className="p-4 rounded-[8px] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3"
          >
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <Select
                label="Type"
                value={kind}
                onChange={(e) => setKind(e.target.value as 'routine' | 'schedule')}
              >
                <option value="routine">Routine (manual, phrase, startup)</option>
                <option value="schedule">Schedule (recurring interval)</option>
              </Select>
              <Input
                label="Name"
                placeholder={kind === 'routine' ? 'Morning check-in' : 'Hourly system check'}
                value={name}
                onChange={(e) => setName(e.target.value)}
                required
              />
            </div>

            {kind === 'routine' ? (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <Select
                  label="Trigger"
                  value={triggerType}
                  onChange={(e) => setTriggerType(e.target.value as 'manual' | 'phrase' | 'startup')}
                >
                  <option value="manual">Run manually</option>
                  <option value="phrase">Voice phrase</option>
                  <option value="startup">On startup</option>
                </Select>
                {triggerType === 'phrase' && (
                  <Input
                    label="Spoken phrase"
                    placeholder="start my morning"
                    value={triggerValue}
                    onChange={(e) => setTriggerValue(e.target.value)}
                    required
                  />
                )}
              </div>
            ) : (
              <Input
                label="Repeat every (minutes)"
                type="number"
                min={1}
                value={intervalMins}
                onChange={(e) => setIntervalMins(Number(e.target.value) || 60)}
                required
              />
            )}

            <Input
              label="Action"
              placeholder="Check system health and list open windows"
              value={goal}
              onChange={(e) => setGoal(e.target.value)}
              required
            />

            <div className="flex justify-end gap-2">
              <Button variant="ghost" size="sm" onClick={() => setShowForm(false)}>
                Cancel
              </Button>
              <Button type="submit" variant="primary" size="sm">
                Save
              </Button>
            </div>
          </form>
        )}

        {loading ? (
          <p className="text-[12px] text-[var(--text-muted)]">Loading automations...</p>
        ) : totalCount === 0 ? (
          <EmptyState
            icon={<CalendarClock className="w-5 h-5" />}
            title="No automations yet"
            action={
              <Button size="sm" variant="primary" onClick={() => setShowForm(true)}>
                New automation
              </Button>
            }
          />
        ) : (
          <div
            role="list"
            aria-label="Automations"
            className="divide-y divide-[var(--border-subtle)] border-t border-b border-[var(--border-subtle)]"
          >
            {routines.map((r) => (
              <div
                key={`routine:${r.id}`}
                role="listitem"
                className="flex items-center gap-3 px-2 py-2.5 hover:bg-[var(--bg-hover)] transition-colors"
              >
                <Zap className="w-4 h-4 text-[var(--text-muted)] shrink-0" />
                <div className="flex-1 min-w-0">
                  <div className="text-[14px] text-[var(--text-primary)] truncate">{r.name}</div>
                  <div className="text-[12px] text-[var(--text-muted)] truncate">
                    Routine · {r.trigger_type === 'phrase' ? `“${r.trigger_value}”` : r.trigger_type} · {r.goal}
                  </div>
                </div>
                <IconButton
                  size="sm"
                  aria-label={`Run ${r.name}`}
                  onClick={() => void handleRunRoutine(r.id)}
                >
                  <Play className="w-3.5 h-3.5" />
                </IconButton>
                <IconButton
                  size="sm"
                  aria-label={`Delete ${r.name}`}
                  onClick={() => void handleDeleteRoutine(r.id)}
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </IconButton>
              </div>
            ))}

            {tasks.map((t) => (
              <div
                key={`task:${t.id}`}
                role="listitem"
                className="flex items-center gap-3 px-2 py-2.5 hover:bg-[var(--bg-hover)] transition-colors"
              >
                <StatusDot tone={t.enabled ? 'success' : 'neutral'} />
                <div className="flex-1 min-w-0">
                  <div className="text-[14px] text-[var(--text-primary)] truncate">{t.name}</div>
                  <div className="text-[12px] text-[var(--text-muted)] truncate">
                    Schedule · {formatFrequency(t.interval_secs)} · {t.goal}
                  </div>
                </div>
                <IconButton
                  size="sm"
                  aria-label={t.enabled ? `Pause ${t.name}` : `Resume ${t.name}`}
                  onClick={() => void handleToggleTask(t)}
                >
                  {t.enabled ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
                </IconButton>
                <IconButton
                  size="sm"
                  aria-label={`Delete ${t.name}`}
                  onClick={() => void handleDeleteTask(t.id)}
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </IconButton>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
