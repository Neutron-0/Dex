export interface ConversationRecord {
  id: string;
  title: string;
  pinned: boolean;
  archived: boolean;
  created_at_ms: number;
  updated_at_ms: number;
  message_count: number;
  preview?: string | null;
}

export interface ConversationMessageRecord {
  id: string;
  conversation_id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp_ms: number;
  execution_id?: string | null;
  status?: string | null;
  steps_json?: string | null;
}

export interface ConversationWithMessages {
  conversation: ConversationRecord;
  messages: ConversationMessageRecord[];
}
