import React, { useEffect, useRef, useState } from 'react';
import { useSkillsStore } from '../../stores/skillsStore';
import {
  Zap,
  Play,
  Code2,
  CheckCircle2,
  AlertCircle,
  Clock,
  RotateCw,
  Plus,
  X,
  FileCode,
  Terminal,
  ShieldCheck,
  Brain,
} from 'lucide-react';

export const SkillsView: React.FC = () => {
  const {
    skills,
    loading,
    error,
    activeRunningId,
    lastResult,
    selectedSkillCode,
    fetchSkills,
    executeSkill,
    readSkillCode,
    selfEngineerSkill,
    clearLastResult,
  } = useSkillsStore();

  const [isTeachingOpen, setIsTeachingOpen] = useState(false);
  const [intentInput, setIntentInput] = useState('');
  const [instructionInput, setInstructionInput] = useState('');
  const [isEngineering, setIsEngineering] = useState(false);
  const [engineeringStatus, setEngineeringStatus] = useState<string | null>(null);

  const [inspectingSkillId, setInspectingSkillId] = useState<string | null>(null);
  const [inspectError, setInspectError] = useState<string | null>(null);

  // Tracked success-dismiss timer: cleared on unmount/re-run so it cannot
  // fire after the modal was manually closed or the view unmounted.
  const successTimerRef = useRef<number | null>(null);
  useEffect(() => {
    return () => {
      if (successTimerRef.current !== null) window.clearTimeout(successTimerRef.current);
    };
  }, []);

  useEffect(() => {
    void fetchSkills();
  }, [fetchSkills]);

  const handleRunSkill = async (id: string) => {
    try {
      await executeSkill(id);
    } catch (e) {
      console.error('Execution error:', e);
    }
  };

  const handleInspectCode = async (id: string) => {
    setInspectingSkillId(id);
    // The store clears the previously loaded code first and rethrows on
    // failure; catch it here so the drawer never shows another skill's
    // source and no unhandled rejection escapes.
    try {
      await readSkillCode(id);
    } catch (err: unknown) {
      setInspectError(String(err));
    }
  };

  const handleStartSelfEngineering = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!intentInput.trim() || !instructionInput.trim()) return;

    setIsEngineering(true);
    setEngineeringStatus('Synthesizing PowerShell script using local Holo3.1-4B model...');

    try {
      setEngineeringStatus('Executing test run & auto-debugging in sandbox...');
      const learned = await selfEngineerSkill(intentInput.trim(), instructionInput.trim());
      setEngineeringStatus(`Success! New skill "${learned.name}" has been engineered and registered — it has not run yet. Use Code to review the script, then Run to test it.`);
      if (successTimerRef.current !== null) window.clearTimeout(successTimerRef.current);
      successTimerRef.current = window.setTimeout(() => {
        successTimerRef.current = null;
        setIsEngineering(false);
        setIsTeachingOpen(false);
        setIntentInput('');
        setInstructionInput('');
        setEngineeringStatus(null);
      }, 1500);
    } catch (err: any) {
      setEngineeringStatus(`Failed to engineer skill: ${err?.message || err}`);
      setIsEngineering(false);
    }
  };

  const [categoryFilter, setCategoryFilter] = useState<'all' | 'preset' | 'system' | 'self_engineered'>('all');

  const presetCount = skills.filter((s) => s.created_by === 'preset').length;
  const systemCount = skills.filter((s) => s.created_by === 'system').length;
  const selfEngineeredCount = skills.filter((s) => s.created_by === 'self_engineered').length;

  const filteredSkills = skills.filter((s) => {
    if (categoryFilter === 'all') return true;
    return s.created_by === categoryFilter;
  });

  return (
    <div className="flex-1 flex flex-col h-full bg-[var(--bg-app)] text-[var(--text-primary)] overflow-y-auto p-6 space-y-6">
      {/* Top Banner */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4 p-5 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] shadow-lg">
        <div>
          <div className="flex items-center gap-2 mb-1">
            <Zap className="w-5 h-5 text-amber-400" />
            <h1 className="text-lg font-bold text-[var(--text-primary)]">Self-Engineering & Native Executable Skills</h1>
            <span className="px-2 py-0.5 rounded-full bg-emerald-500/20 text-emerald-300 text-[10px] font-mono border border-emerald-500/30">
              &lt;20ms Execution
            </span>
          </div>
          <p className="text-xs text-[var(--text-secondary)] max-w-2xl">
            Dex directly triggers lightweight, native Windows automation scripts and integrated workflow skills. It can dynamically engineer new capabilities for itself, auto-debug failing scripts, and learn custom actions from user instructions.
          </p>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <button
            onClick={() => void fetchSkills()}
            disabled={loading}
            className="p-2 rounded-xl bg-[var(--bg-input)] hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-[var(--border-subtle)] transition-colors"
            title="Refresh skills"
          >
            <RotateCw className={`w-4 h-4 ${loading ? 'animate-spin text-[var(--accent)]' : ''}`} />
          </button>

          <button
            onClick={() => setIsTeachingOpen(true)}
            className="flex items-center gap-2 px-3.5 py-2 rounded-xl bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-xs font-medium shadow-lg shadow-[var(--accent)] transition-all"
          >
            <Brain className="w-4 h-4 text-[var(--accent)]" />
            <span>Teach Dex a Skill</span>
          </button>
        </div>
      </div>

      {/* Failure banner: a refused or failed skill must be visible, not only logged */}
      {error && (
        <div className="flex items-start gap-2 p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-[11px] text-rose-200">
          <ShieldCheck className="w-4 h-4 shrink-0 mt-0.5" />
          <span>{error}</span>
        </div>
      )}
      {/* Stats Cards */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-4">
        <button
          type="button"
          aria-pressed={categoryFilter === 'all'}
          onClick={() => setCategoryFilter('all')}
          className={`p-4 rounded-xl border cursor-pointer transition-all text-left ${
            categoryFilter === 'all' ? 'bg-[var(--bg-elevated)] border-[var(--accent-border)]/50 shadow-md' : 'bg-[var(--bg-surface)] border-[var(--border-subtle)]'
          } flex items-center gap-3`}
        >
          <div className="p-2.5 rounded-xl bg-[var(--accent-soft)] text-[var(--accent)] border border-[var(--accent-border)]/20">
            <Zap className="w-5 h-5" />
          </div>
          <div>
            <div className="text-xl font-bold text-[var(--text-primary)]">{skills.length}</div>
            <div className="text-[11px] text-[var(--text-secondary)]">All Registered</div>
          </div>
        </button>

        <button
          type="button"
          aria-pressed={categoryFilter === 'system'}
          onClick={() => setCategoryFilter('system')}
          className={`p-4 rounded-xl border cursor-pointer transition-all text-left ${
            categoryFilter === 'system' ? 'bg-[var(--bg-elevated)] border-amber-500/50 shadow-md' : 'bg-[var(--bg-surface)] border-[var(--border-subtle)]'
          } flex items-center gap-3`}
        >
          <div className="p-2.5 rounded-xl bg-amber-500/10 text-amber-400 border border-amber-500/20">
            <Code2 className="w-5 h-5" />
          </div>
          <div>
            <div className="text-xl font-bold text-[var(--text-primary)]">{systemCount}</div>
            <div className="text-[11px] text-[var(--text-secondary)]">Automation Catalog</div>
          </div>
        </button>

        <button
          type="button"
          aria-pressed={categoryFilter === 'preset'}
          onClick={() => setCategoryFilter('preset')}
          className={`p-4 rounded-xl border cursor-pointer transition-all text-left ${
            categoryFilter === 'preset' ? 'bg-[var(--bg-elevated)] border-cyan-500/50 shadow-md' : 'bg-[var(--bg-surface)] border-[var(--border-subtle)]'
          } flex items-center gap-3`}
        >
          <div className="p-2.5 rounded-xl bg-cyan-500/10 text-cyan-400 border border-cyan-500/20">
            <ShieldCheck className="w-5 h-5" />
          </div>
          <div>
            <div className="text-xl font-bold text-[var(--text-primary)]">{presetCount}</div>
            <div className="text-[11px] text-[var(--text-secondary)]">Windows Presets</div>
          </div>
        </button>

        <button
          type="button"
          aria-pressed={categoryFilter === 'self_engineered'}
          onClick={() => setCategoryFilter('self_engineered')}
          className={`p-4 rounded-xl border cursor-pointer transition-all text-left ${
            categoryFilter === 'self_engineered' ? 'bg-[var(--bg-elevated)] border-pink-500/50 shadow-md' : 'bg-[var(--bg-surface)] border-[var(--border-subtle)]'
          } flex items-center gap-3`}
        >
          <div className="p-2.5 rounded-xl bg-pink-500/10 text-pink-400 border border-pink-500/20">
            <Zap className="w-5 h-5" />
          </div>
          <div>
            <div className="text-xl font-bold text-[var(--text-primary)]">{selfEngineeredCount}</div>
            <div className="text-[11px] text-[var(--text-secondary)]">Self-Engineered</div>
          </div>
        </button>
      </div>

      {/* Execution Feedback Notification */}
      {lastResult && (
        <div className={`p-4 rounded-xl border text-xs flex items-start justify-between gap-3 shadow-md ${
          lastResult.success
            ? 'bg-emerald-950/30 border-emerald-500/40 text-emerald-200'
            : 'bg-rose-950/30 border-rose-500/40 text-rose-200'
        }`}>
          <div className="flex items-start gap-2.5">
            {lastResult.success ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
            ) : (
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
            )}
            <div>
              <div className="font-semibold">
                Skill '{lastResult.skill_id}' {lastResult.success ? 'Executed Successfully' : 'Execution Failed'}
                <span className="ml-2 font-mono text-[10px] text-[var(--text-secondary)]">({lastResult.duration_ms}ms)</span>
              </div>
              <div className="mt-1 text-[11px] font-mono text-[var(--text-secondary)] whitespace-pre-wrap">
                {lastResult.stdout || lastResult.stderr || 'No output stream returned.'}
              </div>
            </div>
          </div>

          <button
            onClick={clearLastResult}
            className="p-1 rounded-lg hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* Grid of Skills */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {filteredSkills.map((skill) => (
          <div
            key={skill.id}
            className="p-4 rounded-xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] hover:border-[var(--border-subtle)] transition-all flex flex-col justify-between shadow-md"
          >
            <div>
              <div className="flex items-center justify-between gap-2 mb-2">
                <span className="font-semibold text-sm text-[var(--text-primary)]">{skill.name}</span>
                <span
                  className={`px-2 py-0.5 rounded-full text-[9px] font-medium uppercase tracking-wider border ${
                    skill.created_by === 'preset'
                      ? 'bg-cyan-500/10 text-cyan-300 border-cyan-500/30'
                      : skill.created_by === 'system'
                      ? 'bg-amber-500/10 text-amber-300 border-amber-500/30'
                      : 'bg-[var(--accent-soft)] text-[var(--accent)] border-[var(--accent-border)]/30'
                  }`}
                >
                  {skill.created_by}
                </span>
              </div>

              <p className="text-xs text-[var(--text-secondary)] mb-3">{skill.description}</p>

              {/* Triggers Tag List */}
              <div className="flex flex-wrap gap-1 mb-4">
                {skill.triggers.map((trigger, idx) => (
                  <span
                    key={idx}
                    className="px-2 py-0.5 rounded-md bg-[var(--bg-elevated)] text-[var(--text-secondary)] text-[10px] font-mono border border-[var(--border-subtle)]"
                  >
                    "{trigger}"
                  </span>
                ))}
              </div>
            </div>

            <div className="pt-3 border-t border-[var(--border-subtle)] flex items-center justify-between text-xs">
              <div className="flex items-center gap-1.5 text-[10px] text-[var(--text-muted)]">
                <Clock className="w-3 h-3" />
                <span>Runs: {skill.execution_count}</span>
              </div>

              <div className="flex items-center gap-1.5">
                <button
                  onClick={() => handleInspectCode(skill.id)}
                  className="px-2.5 py-1 rounded-lg bg-[var(--bg-elevated)] hover:bg-[var(--bg-elevated)] text-[var(--text-secondary)] text-[11px] border border-[var(--border-subtle)] flex items-center gap-1 transition-colors"
                  title="Inspect PowerShell script"
                >
                  <Code2 className="w-3 h-3 text-cyan-400" />
                  <span>Code</span>
                </button>

                <button
                  onClick={() => handleRunSkill(skill.id)}
                  disabled={activeRunningId !== null}
                  className="px-3 py-1 rounded-lg bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-white text-[11px] font-medium shadow-md shadow-[var(--accent)] flex items-center gap-1 transition-colors disabled:opacity-50"
                >
                  <Play className={`w-3 h-3 ${activeRunningId === skill.id ? 'animate-spin' : ''}`} />
                  <span>{activeRunningId === skill.id ? 'Running' : 'Run'}</span>
                </button>
              </div>
            </div>
          </div>
        ))}
      </div>

      {/* Teaching Modal */}
      {isTeachingOpen && (
        <div className="fixed inset-0 bg-black/60 z-50 flex items-center justify-center p-4">
          <div className="w-full max-w-lg rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-6 shadow-2xl space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Brain className="w-5 h-5 text-[var(--accent)]" />
                <h2 className="text-base font-bold text-[var(--text-primary)]">Teach Dex a New Skill</h2>
              </div>
              <button
                onClick={() => setIsTeachingOpen(false)}
                className="p-1 rounded-lg hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <p className="text-xs text-[var(--text-secondary)]">
              Tell Dex what you want it to accomplish and how. Dex uses the local Holo3.1-4B model to draft a PowerShell script for your review before it can run.
            </p>

            <form onSubmit={handleStartSelfEngineering} className="space-y-3">
              <div>
                <label className="block text-[11px] font-medium text-[var(--text-secondary)] mb-1">
                  Intent (What should Dex do?)
                </label>
                <input
                  type="text"
                  maxLength={500}
                  value={intentInput}
                  onChange={(e) => setIntentInput(e.target.value)}
                  placeholder="e.g. Lock PC, Open VS Code Workspace, Turn on Night Light..."
                  required
                  disabled={isEngineering}
                  className="w-full px-3.5 py-2 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)] placeholder-gray-500 focus:outline-none focus:border-[var(--accent-border)]"
                />
              </div>

              <div>
                <label className="block text-[11px] font-medium text-[var(--text-secondary)] mb-1">
                  Instruction / Context (How should it be done?)
                </label>
                <textarea
                  maxLength={8000}
                  value={instructionInput}
                  onChange={(e) => setInstructionInput(e.target.value)}
                  placeholder="e.g. It's Windows+L, or call rundll32.exe user32.dll,LockWorkStation, or set registry key..."
                  required
                  rows={3}
                  disabled={isEngineering}
                  className="w-full px-3.5 py-2 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)] placeholder-gray-500 focus:outline-none focus:border-[var(--accent-border)] resize-none"
                />
              </div>

              {engineeringStatus && (
                <div className="p-3 rounded-xl bg-[var(--accent-soft)] border border-[var(--accent-border)]/40 text-[11px] text-[var(--accent)] font-mono animate-pulse">
                  {engineeringStatus}
                </div>
              )}

              <div className="flex items-center justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setIsTeachingOpen(false)}
                  disabled={isEngineering}
                  className="px-4 py-2 rounded-xl text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={isEngineering || !intentInput.trim() || !instructionInput.trim()}
                  className="px-4 py-2 rounded-xl text-xs font-medium text-white bg-[var(--accent)] hover:bg-[var(--accent-hover)] disabled:opacity-50 flex items-center gap-1.5 shadow-lg shadow-[var(--accent)]"
                >
                  <Zap className="w-3.5 h-3.5" />
                  <span>{isEngineering ? 'Engineering Skill...' : 'Auto-Engineer & Save'}</span>
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Code Inspector Drawer */}
      {inspectingSkillId && (
        <div className="fixed inset-0 bg-black/60 z-50 flex items-center justify-center p-4">
          <div className="w-full max-w-2xl rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] p-6 shadow-2xl space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <FileCode className="w-5 h-5 text-cyan-400" />
                <h2 className="text-base font-bold text-[var(--text-primary)]">
                  Script Inspector: <span className="font-mono text-cyan-300">{inspectingSkillId}.ps1</span>
                </h2>
              </div>
              <button
                onClick={() => setInspectingSkillId(null)}
                className="p-1 rounded-lg hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="p-4 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] font-mono text-xs text-[var(--text-primary)] overflow-x-auto max-h-96">
              {inspectError ? (
                <span className="text-rose-300">Could not read the script: {inspectError}</span>
              ) : (
                <pre>{selectedSkillCode || 'Loading script content...'}</pre>
              )}
            </div>

            <div className="flex items-center justify-between pt-2">
              <span className="text-[11px] text-[var(--text-muted)]">
                Executed natively via PowerShell bypass without LLM overhead.
              </span>
              <button
                onClick={() => setInspectingSkillId(null)}
                className="px-4 py-2 rounded-xl text-xs font-medium text-[var(--text-primary)] bg-[var(--bg-elevated)] hover:bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
              >
                Close
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
