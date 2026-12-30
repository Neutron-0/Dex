// Chat Store — Human-Readable Projection of Execution & Active Conversation

import { create } from 'zustand';
import { ExecutionEvent } from '../types/execution';
import { useConversationStore } from './conversationStore';

export interface ChatStepSummary {
  stepNumber: number;
  intent: string;
  toolName?: string | null;
  status: string;
  observation?: string | null;
}

export interface ChatMessage {
  id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp: number;
  executionId?: string;
  status?: 'running' | 'completed' | 'failed' | 'waiting_approval' | 'cancelled' | 'paused';
  steps?: ChatStepSummary[];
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
  setMessages: (msgs: ChatMessage[]) => void;
  clearMessages: () => void;
  openConversation: (conversationId: string) => Promise<void>;
  startNewChat: () => void;
  setApprovalDialog: (dialog: ApprovalDialogState | null) => void;
  processEvent: (event: ExecutionEvent) => void;
}

const MAX_CHAT_MESSAGES = 300;

function capMessages(msgs: ChatMessage[]): ChatMessage[] {
  if (msgs.length <= MAX_CHAT_MESSAGES) return msgs;
  return msgs.slice(-MAX_CHAT_MESSAGES);
}

function persistIfActive(msg: ChatMessage): void {
  const convId = useConversationStore.getState().activeConversationId;
  if (!convId) return;
  void useConversationStore.getState().persistMessage(convId, msg);
}

export const useChatStore = create<ChatStoreState>((set, get) => ({
  messages: [],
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
    set((state) => ({ messages: capMessages([...state.messages, newMsg]) }));
    persistIfActive(newMsg);
    return id;
  },

  setMessages: (msgs) => set({ messages: capMessages(msgs) }),

  clearMessages: () => set({ messages: [] }),

  openConversation: async (conversationId: string) => {
    const data = await useConversationStore.getState().loadConversation(conversationId);
    if (!data) {
      set({ messages: [] });
      return;
    }
    const hydrated: ChatMessage[] = data.messages.map((m) => {
      let steps: ChatStepSummary[] | undefined;
      if (m.steps_json) {
        try {
          steps = JSON.parse(m.steps_json) as ChatStepSummary[];
        } catch {
          steps = undefined;
        }
      }
      return {
        id: m.id,
        role: m.role,
        content: m.content,
        timestamp: m.timestamp_ms,
        executionId: m.execution_id ?? undefined,
        status: (m.status as ChatMessage['status']) ?? undefined,
        steps,
      };
    });
    set({ messages: capMessages(hydrated) });
  },

  startNewChat: () => {
    useConversationStore.getState().startNewConversation();
    set({ messages: [], inputValue: '' });
  },

  setApprovalDialog: (dialog) => set({ approvalDialog: dialog }),

  processEvent: (event: ExecutionEvent) => {
    const { type, payload } = event;
    const { messages } = get();

    switch (type) {
      case 'ExecutionStarted': {
        const execMessage: ChatMessage = {
          id: uuid(),
          role: 'assistant',
          content: '',
          timestamp: payload.timestamp_ms,
          executionId: payload.execution_id,
          status: 'running',
          steps: [],
        };
        set({ messages: capMessages([...messages, execMessage]) });
        persistIfActive(execMessage);
        break;
      }

      case 'PlanCreated': {
        const updated = messages.map((m) =>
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
        );
        set({ messages: updated });
        const target = updated.find((m) => m.executionId === payload.execution_id && m.role === 'assistant');
        if (target) persistIfActive(target);
        break;
      }

      case 'StepStarted': {
        const updated = messages.map((m) => {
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
        });
        set({ messages: updated });
        break;
      }

      case 'StepCompleted': {
        const updated = messages.map((m) => {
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
        });
        set({ messages: updated });
        const target = updated.find((m) => m.executionId === payload.execution_id && m.role === 'assistant');
        if (target) persistIfActive(target);
        break;
      }

      case 'StepFailed': {
        const updated = messages.map((m) => {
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
        });
        set({ messages: updated });
        const target = updated.find((m) => m.executionId === payload.execution_id && m.role === 'assistant');
        if (target) persistIfActive(target);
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
            m.executionId === payload.execution_id && m.role === 'assistant'
              ? { ...m, status: 'waiting_approval' as const }
              : m
          ),
        });
        break;
      }

      case 'ApprovalResolved': {
        const open = get().approvalDialog;
        const matchesOpen =
          !!open && open.executionId === payload.execution_id && open.stepId === payload.step_id;
        const toolLabel = matchesOpen ? open?.toolName ?? 'step' : 'step';
        const auditMsg: ChatMessage = {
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
        };
        set({
          approvalDialog: matchesOpen ? null : open,
          messages: capMessages([
            ...messages.map((m) =>
              m.executionId === payload.execution_id && m.role === 'assistant'
                ? { ...m, status: 'running' as const }
                : m
            ),
            auditMsg,
          ]),
        });
        persistIfActive(auditMsg);
        break;
      }

      case 'ExecutionCompleted': {
        const found = messages.some(
          (m) => m.executionId === payload.execution_id && m.role === 'assistant'
        );
        if (found) {
          const updated = messages.map((m) =>
            m.executionId === payload.execution_id && m.role === 'assistant'
              ? {
                  ...m,
                  content: payload.final_answer,
                  status: 'completed' as const,
                }
              : m
          );
          set({ messages: updated });
          const target = updated.find((m) => m.executionId === payload.execution_id && m.role === 'assistant');
          if (target) persistIfActive(target);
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
          set({ messages: capMessages([...messages, newMsg]) });
          persistIfActive(newMsg);
        }
        break;
      }

      case 'ExecutionFailed': {
        const found = messages.some(
          (m) => m.executionId === payload.execution_id && m.role === 'assistant'
        );
        if (found) {
          const updated = messages.map((m) =>
            m.executionId === payload.execution_id && m.role === 'assistant'
              ? {
                  ...m,
                  content: m.content || `Execution failed: ${payload.error}`,
                  status: 'failed' as const,
                }
              : m
          );
          set({ messages: updated });
          const target = updated.find((m) => m.executionId === payload.execution_id && m.role === 'assistant');
          if (target) persistIfActive(target);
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
          set({ messages: capMessages([...messages, newMsg]) });
          persistIfActive(newMsg);
        }
        break;
      }

      case 'ExecutionCancelled': {
        const updated = messages.map((m) => {
          if (m.executionId !== payload.execution_id || m.role !== 'assistant') return m;
          return {
            ...m,
            status: 'cancelled' as const,
            steps: m.steps?.map((s) =>
              s.status === 'running' || s.status === 'executing'
                ? { ...s, status: 'cancelled' }
                : s
            ),
          };
        });
        set({ messages: updated });
        const target = updated.find((m) => m.executionId === payload.execution_id && m.role === 'assistant');
        if (target) persistIfActive(target);
        break;
      }

      case 'ExecutionPaused': {
        set({
          messages: messages.map((m) =>
            m.executionId === payload.execution_id && m.role === 'assistant'
              ? { ...m, status: 'paused' as const }
              : m
          ),
        });
        break;
      }

      case 'ExecutionResumed': {
        set({
          messages: messages.map((m) =>
            m.executionId === payload.execution_id && m.role === 'assistant'
              ? { ...m, status: 'running' as const }
              : m
          ),
        });
        break;
      }
    }
  },
}));

function uuid(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  return `msg_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
}
