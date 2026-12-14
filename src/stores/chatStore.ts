// Chat Store — Human-Readable Projection of Execution

import { create } from 'zustand';
import { ExecutionEvent } from '../types/execution';

export interface ChatMessage {
  id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp: number;
  executionId?: string;
  status?: 'running' | 'completed' | 'failed' | 'waiting_approval';
  steps?: {
    stepNumber: number;
    intent: string;
    toolName?: string | null;
    status: string;
    observation?: string | null;
  }[];
}

export interface ApprovalDialogState {
  isOpen: boolean;
  executionId: string;
  stepId: string;
  toolName: string;
  description: string;
  argsJson: string;
}

interface ChatStoreState {
  messages: ChatMessage[];
  inputValue: string;
  approvalDialog: ApprovalDialogState | null;

  setInputValue: (val: string) => void;
  addMessage: (msg: Omit<ChatMessage, 'id' | 'timestamp'>) => string;
  setApprovalDialog: (dialog: ApprovalDialogState | null) => void;
  processEvent: (event: ExecutionEvent) => void;
}

export const useChatStore = create<ChatStoreState>((set, get) => ({
  messages: [
    {
      id: 'welcome',
      role: 'assistant',
      content: 'Hello! I am Dex, your ambient AI companion. How can I help you on Windows today?',
      timestamp: Date.now(),
    },
  ],
  inputValue: '',
  approvalDialog: null,

  setInputValue: (val: string) => set({ inputValue: val }),

  addMessage: (msg) => {
    const id = uuid();
    const newMsg: ChatMessage = {
      ...msg,
      id,
      timestamp: Date.now(),
    };
    set((state) => ({ messages: [...state.messages, newMsg] }));
    return id;
  },

  setApprovalDialog: (dialog) => set({ approvalDialog: dialog }),

  processEvent: (event: ExecutionEvent) => {
    const { type, payload } = event;
    const { messages } = get();

    switch (type) {
      case 'ExecutionStarted': {
        const msgId = uuid();
        const execMessage: ChatMessage = {
          id: msgId,
          role: 'assistant',
          content: '',
          timestamp: payload.timestamp_ms,
          executionId: payload.execution_id,
          status: 'running',
          steps: [],
        };
        set({ messages: [...messages, execMessage] });
        break;
      }

      case 'PlanCreated': {
        set({
          messages: messages.map((m) =>
            m.executionId === payload.execution_id
              ? {
                  ...m,
                  steps: payload.plan.steps.map((s) => ({
                    stepNumber: s.step_number,
                    intent: s.intent,
                    toolName: s.tool_name,
                    status: s.status,
                    observation: s.observation_summary,
                  })),
                }
              : m
          ),
        });
        break;
      }

      case 'StepStarted': {
        set({
          messages: messages.map((m) => {
            if (m.executionId !== payload.execution_id) return m;
            const existingSteps = m.steps || [];
            const stepExists = existingSteps.some((s) => s.stepNumber === payload.step_number);
            const steps = stepExists
              ? existingSteps.map((s) =>
                  s.stepNumber === payload.step_number
                    ? { ...s, status: 'executing', intent: payload.intent, toolName: payload.tool_name }
                    : s
                )
              : [
                  ...existingSteps,
                  {
                    stepNumber: payload.step_number,
                    intent: payload.intent,
                    toolName: payload.tool_name,
                    status: 'executing',
                    observation: null,
                  },
                ];
            return { ...m, steps };
          }),
        });
        break;
      }

      case 'StepCompleted': {
        set({
          messages: messages.map((m) => {
            if (m.executionId !== payload.execution_id) return m;
            const existingSteps = m.steps || [];
            const stepExists = existingSteps.some((s) => s.stepNumber === payload.step_number);
            const steps = stepExists
              ? existingSteps.map((s) =>
                  s.stepNumber === payload.step_number
                    ? { ...s, status: 'success', observation: payload.observation_summary }
                    : s
                )
              : [
                  ...existingSteps,
                  {
                    stepNumber: payload.step_number,
                    intent: `Step ${payload.step_number}`,
                    toolName: null,
                    status: 'success',
                    observation: payload.observation_summary,
                  },
                ];
            return { ...m, steps };
          }),
        });
        break;
      }

      case 'StepFailed': {
        set({
          messages: messages.map((m) => {
            if (m.executionId !== payload.execution_id) return m;
            const existingSteps = m.steps || [];
            const stepExists = existingSteps.some((s) => s.stepNumber === payload.step_number);
            const steps = stepExists
              ? existingSteps.map((s) =>
                  s.stepNumber === payload.step_number
                    ? { ...s, status: 'failed', observation: payload.error }
                    : s
                )
              : [
                  ...existingSteps,
                  {
                    stepNumber: payload.step_number,
                    intent: `Step ${payload.step_number}`,
                    toolName: null,
                    status: 'failed',
                    observation: payload.error,
                  },
                ];
            return { ...m, steps };
          }),
        });
        break;
      }

      case 'ApprovalRequested': {
        set({
          approvalDialog: {
            isOpen: true,
            executionId: payload.execution_id,
            stepId: payload.step_id,
            toolName: payload.tool_name,
            description: payload.description,
            argsJson: payload.args_json,
          },
          messages: messages.map((m) =>
            m.executionId === payload.execution_id ? { ...m, status: 'waiting_approval' as const } : m
          ),
        });
        break;
      }

      case 'ApprovalResolved': {
        const open = get().approvalDialog;
        // Only the dialog that asked for this decision may close. A
        // resolution for another run (or another step) must not dismiss a
        // pending question — the user would never answer it.
        const matchesOpen =
          !!open && open.executionId === payload.execution_id && open.stepId === payload.step_id;
        const toolLabel = matchesOpen ? open?.toolName ?? 'step' : 'step';
        set({
          approvalDialog: matchesOpen ? null : open,
          messages: [
            ...messages.map((m) =>
              m.executionId === payload.execution_id ? { ...m, status: 'running' as const } : m
            ),
            // Persist the decision in the transcript: "did I approve that
            // delete?" must be answerable after the run, not just while the
            // modal was open.
            {
              id: uuid(),
              role: 'system',
              content:
                payload.step_id === '__plan__'
                  ? payload.approved
                    ? 'Approved plan — execution will proceed'
                    : 'Rejected plan — nothing was executed'
                  : payload.approved
                    ? `Approved: ${toolLabel} (step ${payload.step_id})`
                    : `Rejected: ${toolLabel} (step ${payload.step_id}) — action was not executed`,
              timestamp: payload.timestamp_ms,
              executionId: payload.execution_id,
            },
          ],
        });
        break;
      }

      case 'ExecutionCompleted': {
        const found = messages.some((m) => m.executionId === payload.execution_id);
        if (found) {
          set({
            messages: messages.map((m) =>
              m.executionId === payload.execution_id
                ? {
                    ...m,
                    content: payload.final_answer,
                    status: 'completed',
                  }
                : m
            ),
          });
        } else {
          const newMsg: ChatMessage = {
            id: uuid(),
            role: 'assistant',
            content: payload.final_answer,
            timestamp: payload.timestamp_ms || Date.now(),
            executionId: payload.execution_id,
            status: 'completed',
            steps: [],
          };
          set({ messages: [...messages, newMsg] });
        }
        break;
      }

      case 'ExecutionFailed': {
        const found = messages.some((m) => m.executionId === payload.execution_id);
        if (found) {
          set({
            messages: messages.map((m) =>
              m.executionId === payload.execution_id
                ? {
                    ...m,
                    content: m.content || `Execution failed: ${payload.error}`,
                    status: 'failed',
                  }
                : m
            ),
          });
        } else {
          const newMsg: ChatMessage = {
            id: uuid(),
            role: 'assistant',
            content: `Execution failed: ${payload.error}`,
            timestamp: payload.timestamp_ms || Date.now(),
            executionId: payload.execution_id,
            status: 'failed',
            steps: [],
          };
          set({ messages: [...messages, newMsg] });
        }
        break;
      }
    }
  },
}));

function uuid(): string {
  return Math.random().toString(36).substring(2, 9);
}
