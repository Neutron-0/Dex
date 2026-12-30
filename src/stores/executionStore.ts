// Execution Store — Authoritative Cache of Execution State

import { create } from 'zustand';
import { Execution, ExecutionEvent, ExecutionPlan, ExecutionStatus, ExecutionStep, StepStatus } from '../types/execution';
import { tauriService, isTauri } from '../services/tauri';
import { useGraphStore } from './graphStore';
import { useChatStore } from './chatStore';

// In-flight approval resolutions, keyed by execution:step, to make
// double-clicks on Authorize/Reject idempotent.
const approvalInFlight = new Set<string>();

// Monotonic load sequence: a load issued earlier must never overwrite the
// result of a load (or a live run) that started after it.
let loadExecutionSeq = 0;

interface ExecutionStoreState {
  currentExecution: Execution | null;
  activeStepId: string | null;
  status: ExecutionStatus;
  isExecuting: boolean;
  error: string | null;
  
  // Actions
  startExecution: (goal: string, dryRun?: boolean) => Promise<string>;
  cancelExecution: () => Promise<void>;
  pauseExecution: () => Promise<void>;
  resumeExecution: () => Promise<void>;
  approveStep: (executionId: string, stepId: string, approved: boolean) => Promise<void>;
  clearLoadedExecution: () => boolean;
  processEvent: (event: ExecutionEvent) => void;
  loadExecution: (executionId: string) => Promise<void>;
}

export const useExecutionStore = create<ExecutionStoreState>((set, get) => ({
  currentExecution: null,
  activeStepId: null,
  status: 'idle',
  isExecuting: false,
  error: null,

  startExecution: async (goal: string, dryRun = false) => {
    // Single-flight: voice/chat/widget paths must not spawn competing
    // executions whose terminal events clobber each other's UI state.
    // (Thrown before any state mutation so a running execution is untouched.)
    if (get().isExecuting) {
      throw new Error('An execution is already in progress');
    }
    try {
      set({ status: 'received', isExecuting: true, error: null });
      const executionId = await tauriService.startExecution(goal, dryRun);
      // The backend emits `ExecutionStarted` *before* this invoke resolves,
      // and the event may arrive first. Replacing the record here would
      // erase the plan/steps that already arrived, so only initialize when
      // no matching execution is present.
      set((state) =>
        state.currentExecution?.id === executionId
          ? state
          : {
              currentExecution: {
                id: executionId,
                goal,
                created_at_ms: Date.now(),
                updated_at_ms: Date.now(),
                status: 'received',
                plan_history: [],
                steps: [],
                dry_run: dryRun,
              },
            }
      );

      // In browser mock mode, simulate realistic plan progression
      if (!isTauri()) {
        const step1: ExecutionStep = {
          id: 'step_1',
          step_number: 1,
          plan_version: 1,
          intent: `Analyze context and inspect parameters for: "${goal}"`,
          thought: 'Verifying environment capabilities and active workspace',
          tool_name: 'inspect_environment',
          dependencies: [],
          status: 'success',
          requires_approval: false,
          observation_summary: 'Target process and environment resolved safely.',
          started_at_ms: Date.now(),
          completed_at_ms: Date.now() + 50,
        };
        const step2: ExecutionStep = {
          id: 'step_2',
          step_number: 2,
          plan_version: 1,
          intent: 'Execute native operation and synthesize findings',
          thought: 'Executing requested system stats query',
          tool_name: 'get_system_stats',
          dependencies: [{ prerequisite_step_id: 'step_1', dependency_type: 'control_flow' }],
          status: 'success',
          requires_approval: false,
          observation_summary: 'CPU is at 8.5%, 14.2 / 32.0 GB RAM used, battery 100% (plugged in).',
          started_at_ms: Date.now() + 60,
          completed_at_ms: Date.now() + 120,
        };

        setTimeout(() => {
          const startedEv: ExecutionEvent = {
            type: 'ExecutionStarted',
            payload: {
              execution_id: executionId,
              goal,
              timestamp_ms: Date.now() - 350,
            },
          };
          const planEv: ExecutionEvent = {
            type: 'PlanCreated',
            payload: {
              execution_id: executionId,
              plan: {
                version: 1,
                goal,
                steps: [step1, step2],
                created_at_ms: Date.now(),
              },
              timestamp_ms: Date.now(),
            },
          };
          const completedEv: ExecutionEvent = {
            type: 'ExecutionCompleted',
            payload: {
              execution_id: executionId,
              final_answer: `Here is what I found for "${goal}":\n\n- **CPU & Memory:** 8.5% CPU, 14.2 GB / 32.0 GB RAM\n- **Power:** 100% (Plugged in)\n- **Status:** Everything is running smoothly.`,
              total_duration_ms: 320,
              timestamp_ms: Date.now(),
            },
          };
          get().processEvent(startedEv);
          get().processEvent(planEv);
          get().processEvent(completedEv);
          useChatStore.getState().processEvent(startedEv);
          useChatStore.getState().processEvent(planEv);
          useChatStore.getState().processEvent(completedEv);
          useGraphStore.getState().processEvent(startedEv);
          useGraphStore.getState().processEvent(planEv);
          useGraphStore.getState().processEvent(completedEv);
        }, 400);
      }

      return executionId;
    } catch (e: unknown) {
      // Record the refusal (e.g. backend single-actuator guard: another run
      // is active) so error surfaces can show it, not only the caller.
      // But if ExecutionStarted already arrived, the backend run is live:
      // reconcile against it instead of marking failed locally (which
      // hid the controls and let the UI start a competing run).
      const arrived = get().currentExecution;
      let reconciled = false;
      if (arrived) {
        try {
          const latest = await tauriService.getExecution(arrived.id);
          if (
            latest &&
            (latest.status === 'received' ||
              latest.status === 'planning' ||
              latest.status === 'executing' ||
              latest.status === 'waiting_approval' ||
              latest.status === 'paused')
          ) {
            set({
              currentExecution: latest,
              status: latest.status,
              isExecuting: true,
              error: String(e),
            });
            reconciled = true;
          }
        } catch {
          // Fall through to the failed marking below.
        }
      }
      if (!reconciled) {
        set({ status: 'failed', isExecuting: false, error: String(e) });
      }
      throw e;
    }
  },

  cancelExecution: async () => {
    const current = get().currentExecution;
    if (current) {
      try {
        await tauriService.cancelExecution(current.id);
        set({ status: 'cancelled', isExecuting: false, error: null });
      } catch (e: unknown) {
        // Backend cancel failed (e.g. already finished): stay truthful —
        // keep the executing state and surface the error instead of
        // optimistically showing "cancelled".
        set({ error: String(e) });
      }
    }
  },

  pauseExecution: async () => {
    const current = get().currentExecution;
    if (!current) return;
    try {
      await tauriService.pauseExecution(current.id);
      set({ status: 'paused', error: null });
    } catch (e: unknown) {
      set({ error: String(e) });
    }
  },

  resumeExecution: async () => {
    const current = get().currentExecution;
    if (!current) return;
    try {
      await tauriService.resumeExecution(current.id);
      set({ status: 'executing', error: null });
    } catch (e: unknown) {
      set({ error: String(e) });
    }
  },

  approveStep: async (executionId: string, stepId: string, approved: boolean) => {
    // The execution id is explicit: the approval dialog captures the run
    // that asked for permission, and the answer must be delivered to that
    // run even if the user opened a history entry in the meantime.
    const flightKey = `${executionId}:${stepId}`;
    if (approvalInFlight.has(flightKey)) return;
    approvalInFlight.add(flightKey);
    try {
      await tauriService.approveStep(executionId, stepId, approved);
      set({ error: null });
    } catch (e: unknown) {
      set({ error: String(e) });
      throw e;
    } finally {
      approvalInFlight.delete(flightKey);
    }
  },

  // After a backend history wipe, drop the in-memory projections too —
  // previously the UI told users to restart the app to see a clean state
  // while the deleted runs stayed on screen. Refuses while executing.
  clearLoadedExecution: () => {
    if (get().isExecuting) return false;
    set({ currentExecution: null, status: 'idle', activeStepId: null, error: null });
    return true;
  },

  loadExecution: async (executionId: string) => {
    // Never hijack a live run: replacing `currentExecution` with a past
    // execution disconnects the live controls (pause/resume/cancel) and
    // makes later live events match nothing. The backend keeps running
    // either way, so the UI would silently lose track of it. The guard is
    // re-checked after the await (a run may start, or a second History open
    // may supersede this one, while the fetch is in flight).
    const mySeq = ++loadExecutionSeq;
    const live = get().currentExecution;
    if (get().isExecuting && live && live.id !== executionId) {
      throw new Error(
        'Cannot open a past execution while another run is active — cancel or finish the current run first.'
      );
    }
    const exec = await tauriService.getExecution(executionId);
    if (mySeq !== loadExecutionSeq) {
      // A newer load superseded this one; its result wins.
      return;
    }
    const nowLive = get().currentExecution;
    if (get().isExecuting && nowLive && nowLive.id !== executionId) {
      throw new Error(
        'Cannot open a past execution while another run is active — cancel or finish the current run first.'
      );
    }
    if (!exec) {
      // Summaries can outlive the in-memory runtime record (e.g. after a
      // restart). Silently resolving here navigated History to a stale
      // graph as if the entry had opened.
      throw new Error('Execution record no longer available (it may have been cleared or the app restarted).');
    }
    set({
      currentExecution: exec,
      status: exec.status,
      activeStepId: exec.active_step_id || null,
      error: null,
      // Waiting/paused runs are still in flight from the user's point of
      // view (approvable/resumable); treating them as idle would let the
      // UI start a competing run (backend refuses, but confusingly).
      isExecuting:
        exec.status === 'executing' ||
        exec.status === 'planning' ||
        exec.status === 'waiting_approval' ||
        exec.status === 'paused',
    });
    // History replay receives no PlanCreated event — rebuild the graph
    // from the loaded steps so the Graph tab shows THIS execution, not
    // whatever the previous run left behind.
    useGraphStore.getState().setGraphFromSteps(exec.goal, exec.steps ?? [], exec.id);
    // A run loaded mid-approval must still be approvable: rebuild the
    // dialog from its pending step instead of parking it with no UI path.
    if (exec.status === 'waiting_approval') {
      const steps = exec.steps ?? [];
      const pendingStep =
        steps.find((s) => s.id === exec.active_step_id && s.status === 'waiting_approval') ??
        steps.find((s) => s.status === 'waiting_approval');
      if (pendingStep) {
        useChatStore.getState().setApprovalDialog({
          isOpen: true,
          executionId: exec.id,
          stepId: pendingStep.id,
          toolName: pendingStep.tool_name || 'step',
          description: pendingStep.intent || '',
          argsJson: pendingStep.tool_arguments
            ? JSON.stringify(pendingStep.tool_arguments, null, 2)
            : '',
        });
      }
    }
  },

  processEvent: (event: ExecutionEvent) => {
    const { type, payload } = event;
    const current = get().currentExecution;

    switch (type) {
      case 'ExecutionStarted':
        // A late/duplicate start event must not wipe steps that already
        // arrived for the same execution.
        set({
          status: 'received',
          isExecuting: true,
          currentExecution:
            current && current.id === payload.execution_id
              ? {
                  ...current,
                  status: 'received',
                  updated_at_ms: payload.timestamp_ms,
                }
              : {
                  id: payload.execution_id,
                  goal: payload.goal,
                  created_at_ms: payload.timestamp_ms,
                  updated_at_ms: payload.timestamp_ms,
                  status: 'received',
                  plan_history: [],
                  steps: [],
                },
        });
        break;

      case 'PlanCreated':
        if (current && current.id === payload.execution_id) {
          set({
            status: 'planning',
            currentExecution: {
              ...current,
              current_plan: payload.plan,
              plan_history: [...current.plan_history, payload.plan],
              steps: payload.plan.steps,
              updated_at_ms: payload.timestamp_ms,
            },
          });
        }
        break;

      case 'PlanUpdated':
        if (current && current.id === payload.execution_id) {
          set({
            status: 'replanning',
            currentExecution: {
              ...current,
              current_plan: payload.plan,
              plan_history: [...current.plan_history, payload.plan],
              steps: payload.plan.steps,
              updated_at_ms: payload.timestamp_ms,
            },
          });
        }
        break;

      case 'StepStarted':
        if (current && current.id === payload.execution_id) {
          const exists = current.steps.some((s) => s.id === payload.step_id);
          const updatedSteps = exists
            ? current.steps.map((s) =>
                s.id === payload.step_id
                  ? { ...s, status: 'executing' as StepStatus, started_at_ms: payload.timestamp_ms }
                  : s
              )
            : [
                ...current.steps,
                {
                  id: payload.step_id,
                  step_number: payload.step_number,
                  plan_version: 1,
                  intent: payload.intent,
                  thought: '',
                  tool_name: payload.tool_name,
                  dependencies: [],
                  status: 'executing' as StepStatus,
                  requires_approval: false,
                  started_at_ms: payload.timestamp_ms,
                },
              ];
          set({
            status: 'executing',
            activeStepId: payload.step_id,
            currentExecution: {
              ...current,
              status: 'executing',
              steps: updatedSteps,
              active_step_id: payload.step_id,
              updated_at_ms: payload.timestamp_ms,
            },
          });
        }
        break;

      case 'ToolCompleted':
        if (current && current.id === payload.execution_id) {
          const updatedSteps = current.steps.map((s) =>
            s.id === payload.step_id
              ? {
                  ...s,
                  status: 'success' as StepStatus,
                  observation_summary: payload.observation_summary,
                  payload_ref: payload.payload_ref,
                  completed_at_ms: payload.timestamp_ms,
                }
              : s
          );
          set({
            currentExecution: {
              ...current,
              steps: updatedSteps,
              updated_at_ms: payload.timestamp_ms,
            },
          });
        }
        break;

      case 'StepCompleted':
        if (current && current.id === payload.execution_id) {
          const exists = current.steps.some((s) => s.id === payload.step_id);
          const updatedSteps = exists
            ? current.steps.map((s) =>
                s.id === payload.step_id
                  ? {
                      ...s,
                      status: 'success' as StepStatus,
                      observation_summary: payload.observation_summary || s.observation_summary,
                      completed_at_ms: payload.timestamp_ms,
                    }
                  : s
              )
            : [
                ...current.steps,
                {
                  id: payload.step_id,
                  step_number: payload.step_number,
                  plan_version: 1,
                  intent: `Step ${payload.step_number}`,
                  thought: '',
                  dependencies: [],
                  status: 'success' as StepStatus,
                  requires_approval: false,
                  observation_summary: payload.observation_summary,
                  completed_at_ms: payload.timestamp_ms,
                },
              ];
          set({
            currentExecution: {
              ...current,
              steps: updatedSteps,
              active_step_id: null,
              updated_at_ms: payload.timestamp_ms,
            },
            activeStepId: null,
          });
        }
        break;

      case 'StepFailed':
        if (current && current.id === payload.execution_id) {
          const exists = current.steps.some((s) => s.id === payload.step_id);
          const updatedSteps = exists
            ? current.steps.map((s) =>
                s.id === payload.step_id
                  ? {
                      ...s,
                      status: 'failed' as StepStatus,
                      error: payload.error,
                      completed_at_ms: payload.timestamp_ms,
                    }
                  : s
              )
            : [
                ...current.steps,
                {
                  id: payload.step_id,
                  step_number: payload.step_number,
                  plan_version: 1,
                  intent: `Step ${payload.step_number}`,
                  thought: '',
                  dependencies: [],
                  status: 'failed' as StepStatus,
                  requires_approval: false,
                  error: payload.error,
                  completed_at_ms: payload.timestamp_ms,
                },
              ];
          set({
            currentExecution: {
              ...current,
              steps: updatedSteps,
              active_step_id: null,
              updated_at_ms: payload.timestamp_ms,
            },
            activeStepId: null,
          });
        }
        break;

      case 'ApprovalRequested':
        // Ignore approval events for executions that aren't current.
        if (current && current.id !== payload.execution_id) break;
        set({
          status: 'waiting_approval',
          ...(current && current.id === payload.execution_id
            ? {
                currentExecution: {
                  ...current,
                  steps: current.steps.map((s) =>
                    s.id === payload.step_id ? { ...s, status: 'waiting_approval' as StepStatus } : s
                  ),
                },
              }
            : {}),
        });
        break;

      case 'ApprovalResolved':
        if (current && current.id !== payload.execution_id) break;
        // A rejection must not leave the step looking pending/executing:
        // project the decision onto the step (cancelled on reject).
        set({
          status: 'executing',
          ...(current && current.id === payload.execution_id
            ? {
                currentExecution: {
                  ...current,
                  steps: current.steps.map((s) =>
                    s.id === payload.step_id
                      ? { ...s, status: (payload.approved ? 'pending' : 'cancelled') as StepStatus }
                      : s
                  ),
                },
              }
            : {}),
        });
        break;

      case 'ExecutionCompleted':
        if (current && current.id !== payload.execution_id) break;
        set({
          status: 'completed',
          isExecuting: false,
          activeStepId: null,
          ...(current && current.id === payload.execution_id
            ? {
                currentExecution: {
                  ...current,
                  status: 'completed',
                  final_answer: payload.final_answer,
                  updated_at_ms: payload.timestamp_ms,
                },
              }
            : {}),
        });
        break;

      case 'ExecutionFailed':
        if (current && current.id !== payload.execution_id) break;
        set({
          status: 'failed',
          isExecuting: false,
          activeStepId: null,
          // Surface the failure reason in the global banner too: the
          // step-level error was only visible inside the graph.
          error: payload.error,
          ...(current && current.id === payload.execution_id
            ? {
                currentExecution: {
                  ...current,
                  status: 'failed',
                  error: payload.error,
                  updated_at_ms: payload.timestamp_ms,
                },
              }
            : {}),
        });
        break;

      case 'ExecutionCancelled':
        if (current && current.id !== payload.execution_id) break;
        set({
          status: 'cancelled',
          isExecuting: false,
          activeStepId: null,
          ...(current && current.id === payload.execution_id
            ? {
                currentExecution: {
                  ...current,
                  status: 'cancelled' as ExecutionStatus,
                  active_step_id: null,
                  updated_at_ms: payload.timestamp_ms,
                  steps: current.steps.map((s) =>
                    s.status === 'pending' || s.status === 'executing'
                      ? { ...s, status: 'cancelled' as StepStatus }
                      : s
                  ),
                },
              }
            : {}),
        });
        break;

      case 'ExecutionPaused':
        if (current && current.id !== payload.execution_id) break;
        set({
          status: 'paused',
          ...(current && current.id === payload.execution_id
            ? {
                currentExecution: {
                  ...current,
                  status: 'paused' as ExecutionStatus,
                  updated_at_ms: payload.timestamp_ms,
                },
              }
            : {}),
        });
        break;

      case 'ExecutionResumed':
        if (current && current.id !== payload.execution_id) break;
        set({
          status: 'executing',
          ...(current && current.id === payload.execution_id
            ? {
                currentExecution: {
                  ...current,
                  status: 'executing' as ExecutionStatus,
                  updated_at_ms: payload.timestamp_ms,
                },
              }
            : {}),
        });
        break;
    }
  },
}));
