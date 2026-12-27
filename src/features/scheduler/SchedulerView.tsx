import React, { useCallback, useEffect, useState } from 'react';
import { Clock, Plus, Trash2, Power, Play, Sparkles } from 'lucide-react';
import { safeInvoke } from '../../services/tauriBridge';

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

export const SchedulerView: React.FC = () => {
  const [tasks, setTasks] = useState<ScheduledTaskItem[]>([]);
  const [routines, setRoutines] = useState<RoutineItem[]>([]);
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
      setTasks(list);
      setRoutines(rList);
      setError(null);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  const handleSaveRoutine = async () => {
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

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCreate = async () => {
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

  const handleDelete = async (id: string) => {
    try {
      await safeInvoke<boolean>('delete_scheduled_task', { id });
      setTasks((prev) => prev.filter((t) => t.id !== id));
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200 p-6 space-y-6 overflow-y-auto">
      <div>
        <h2 className="text-base font-bold text-gray-100 flex items-center gap-2">
          <Clock className="w-5 h-5 text-violet-400" />
          Scheduled Tasks
        </h2>
        <p className="text-xs text-gray-400 mt-0.5">
          View, toggle, or delete recurring local tasks run automatically by Dex.
        </p>
      </div>

      {error && (
        <p className="text-xs text-rose-300 px-3 py-2 rounded-xl bg-rose-600/10 border border-rose-500/40">
          {error}
        </p>
      )}

      <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
        <h3 className="text-xs font-semibold text-gray-300">Add Scheduled Task</h3>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
          <input
            type="text"
            placeholder="Name (e.g. Morning Check)"
            value={name}
            onChange={(e) => setName(e.target.value)}
            className="px-3 py-2 rounded-xl bg-[#1a1b2b] border border-[#2a2c44] text-xs text-gray-100 focus:outline-none focus:border-violet-500"
          />
          <input
            type="text"
            placeholder="Goal for Dex to execute"
            value={goal}
            onChange={(e) => setGoal(e.target.value)}
            className="px-3 py-2 rounded-xl bg-[#1a1b2b] border border-[#2a2c44] text-xs text-gray-100 focus:outline-none focus:border-violet-500"
          />
          <div className="flex items-center gap-2">
            <input
              type="number"
              min={1}
              value={intervalMins}
              onChange={(e) => setIntervalMins(Number(e.target.value) || 1)}
              className="w-24 px-3 py-2 rounded-xl bg-[#1a1b2b] border border-[#2a2c44] text-xs text-gray-100 focus:outline-none focus:border-violet-500"
            />
            <span className="text-xs text-gray-400">min</span>
            <button
              onClick={() => void handleCreate()}
              className="ml-auto px-3 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 text-white text-xs font-medium flex items-center gap-1"
            >
              <Plus className="w-3.5 h-3.5" /> Add
            </button>
          </div>
        </div>
      </div>

      {loading ? (
        <p className="text-xs text-gray-500">Loading scheduled tasks…</p>
      ) : tasks.length === 0 ? (
        <p className="text-xs text-gray-500">No scheduled tasks yet.</p>
      ) : (
        <div className="space-y-2">
          {tasks.map((t) => (
            <div
              key={t.id}
              className="p-3.5 rounded-xl bg-[#141522] border border-[#24263a] flex items-center justify-between gap-3"
            >
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="text-xs font-semibold text-gray-100">{t.name}</span>
                  <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-violet-600/20 text-violet-300">
                    every {Math.round(t.interval_secs / 60)}m
                  </span>
                </div>
                <p className="text-xs text-gray-400 truncate mt-0.5">{t.goal}</p>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <button
                  onClick={() => void handleToggle(t)}
                  title={t.enabled ? 'Disable' : 'Enable'}
                  className={`p-1.5 rounded-lg border text-xs ${
                    t.enabled
                      ? 'bg-emerald-600/20 border-emerald-500/40 text-emerald-300'
                      : 'bg-gray-800/40 border-gray-700 text-gray-500'
                  }`}
                >
                  <Power className="w-3.5 h-3.5" />
                </button>
                <button
                  onClick={() => void handleDelete(t.id)}
                  title="Delete"
                  className="p-1.5 rounded-lg bg-rose-600/10 hover:bg-rose-600/20 border border-rose-500/30 text-rose-300"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      <div className="pt-4 border-t border-[#1e2030] space-y-4">
        <div>
          <h3 className="text-sm font-bold text-gray-100 flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-cyan-400" />
            Saved &amp; Triggered Routines (Teach-a-Routine)
          </h3>
          <p className="text-xs text-gray-400 mt-0.5">
            Save reusable workflows with manual, phrase, or startup triggers. Risky steps still require approval.
          </p>
        </div>

        <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] grid grid-cols-1 md:grid-cols-4 gap-2">
          <input
            type="text"
            placeholder="Routine name"
            value={rName}
            onChange={(e) => setRName(e.target.value)}
            className="px-3 py-2 rounded-xl bg-[#1a1b2b] border border-[#2a2c44] text-xs text-gray-100 focus:outline-none focus:border-cyan-500"
          />
          <select
            value={rTriggerType}
            onChange={(e) => setRTriggerType(e.target.value as 'manual' | 'phrase' | 'startup')}
            className="px-3 py-2 rounded-xl bg-[#1a1b2b] border border-[#2a2c44] text-xs text-gray-100 focus:outline-none focus:border-cyan-500"
          >
            <option value="manual">Manual</option>
            <option value="phrase">Voice/Phrase Trigger</option>
            <option value="startup">On Startup</option>
          </select>
          <input
            type="text"
            placeholder={rTriggerType === 'phrase' ? 'Trigger phrase' : 'Goal to execute'}
            value={rTriggerType === 'phrase' ? rTriggerValue : rGoal}
            onChange={(e) =>
              rTriggerType === 'phrase' ? setRTriggerValue(e.target.value) : setRGoal(e.target.value)
            }
            className="px-3 py-2 rounded-xl bg-[#1a1b2b] border border-[#2a2c44] text-xs text-gray-100 focus:outline-none focus:border-cyan-500"
          />
          <div className="flex items-center gap-2">
            {rTriggerType === 'phrase' && (
              <input
                type="text"
                placeholder="Goal"
                value={rGoal}
                onChange={(e) => setRGoal(e.target.value)}
                className="flex-1 px-3 py-2 rounded-xl bg-[#1a1b2b] border border-[#2a2c44] text-xs text-gray-100 focus:outline-none focus:border-cyan-500"
              />
            )}
            <button
              onClick={() => void handleSaveRoutine()}
              className="ml-auto px-3 py-2 rounded-xl bg-cyan-600 hover:bg-cyan-500 text-white text-xs font-medium flex items-center gap-1"
            >
              <Plus className="w-3.5 h-3.5" /> Save
            </button>
          </div>
        </div>

        <div className="space-y-2">
          {routines.map((r) => (
            <div
              key={r.id}
              className="p-3.5 rounded-xl bg-[#141522] border border-[#24263a] flex items-center justify-between gap-3"
            >
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="text-xs font-semibold text-gray-100">{r.name}</span>
                  <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-cyan-600/20 text-cyan-300">
                    {r.trigger_type}
                  </span>
                </div>
                <p className="text-xs text-gray-400 truncate mt-0.5">{r.goal}</p>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <button
                  onClick={() => void handleRunRoutine(r.id)}
                  title="Run routine"
                  className="p-1.5 rounded-lg bg-emerald-600/20 border border-emerald-500/40 text-emerald-300"
                >
                  <Play className="w-3.5 h-3.5" />
                </button>
                <button
                  onClick={() => void handleDeleteRoutine(r.id)}
                  title="Delete routine"
                  className="p-1.5 rounded-lg bg-rose-600/10 hover:bg-rose-600/20 border border-rose-500/30 text-rose-300"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
