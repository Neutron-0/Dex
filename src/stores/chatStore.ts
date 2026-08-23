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
          messages: messages.map((m) =>
            m.executionId === payload.execution_id
              ? {
                  ...m,
                  steps: (m.steps || []).map((s) =>
                    s.stepNumber === payload.step_number ? { ...s, status: 'executing' } : s
                  ),
                }
              : m
          ),
        });
        break;
      }

      case 'StepCompleted': {
        set({
          messages: messages.map((m) =>
            m.executionId === payload.execution_id
              ? {
                  ...m,
                  steps: (m.steps || []).map((s) =>
                    s.stepNumber === payload.step_number
                      ? { ...s, status: 'success', observation: payload.observation_summary }
                      : s
                  ),
                }
              : m
          ),
        });
        break;
      }

      case 'StepFailed': {
        set({
          messages: messages.map((m) =>
            m.executionId === payload.execution_id
              ? {
                  ...m,
                  steps: (m.steps || []).map((s) =>
                    s.stepNumber === payload.step_number
                      ? { ...s, status: 'failed', observation: payload.error }
                      : s
                  ),
                }
              : m
          ),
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
        });
        break;
      }

      case 'ApprovalResolved': {
        set({ approvalDialog: null });
        break;
      }

      case 'ExecutionCompleted': {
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
        break;
      }

      case 'ExecutionFailed': {
        set({
          messages: messages.map((m) =>
            m.executionId === payload.execution_id
              ? {
                  ...m,
                  content: `Execution failed: ${payload.error}`,
                  status: 'failed',
                }
              : m
          ),
        });
        break;
      }
    }
  },
}));

function uuid(): string {
  return Math.random().toString(36).substring(2, 9);
}
