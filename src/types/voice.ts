//! Voice Type Definitions for Frontend Projections

export type DictationMode = 'push_to_talk' | 'toggle';

export type VoiceSessionType = 'dictation' | 'assistant';

export type DevCaseMode = 'normal' | 'camel_case' | 'snake_case' | 'kebab_case' | 'pascal_case';

export interface LanguageProfile {
  spoken_punctuation: boolean;
  remove_fillers: boolean;
  auto_capitalize: boolean;
  dev_case_mode: DevCaseMode;
  language: string;
}

export type VoiceState =
  | 'idle'
  | 'listening'
  | 'transcribing'
  | 'routing'
  | 'cancellation_requested'
  | 'stopping'
  | 'cancelled'
  | 'error';

export interface SomBadgeItem {
  number: number;
  element_id: string;
  name: string;
  center_x: number;
  center_y: number;
  bounds: {
    left: number;
    top: number;
    width: number;
    height: number;
  };
}

export interface VoiceLatencyMetrics {
  capture_finalization_ms: number;
  vad_ms: number;
  queue_wait_ms: number;
  asr_ms: number;
  formatting_ms: number;
  injection_ms: number;
  total_latency_ms: number;
}

export type VoiceEvent =
  | {
      type: 'RecordingStarted';
      payload: {
        session_id: string;
        mode: DictationMode;
        session_type: VoiceSessionType;
      };
    }
  | {
      type: 'AudioLevel';
      payload: {
        session_id: string;
        db: number;
        level: number;
      };
    }
  | {
      type: 'PartialTranscript';
      payload: {
        session_id: string;
        partial: string;
      };
    }
  | {
      type: 'TranscriptionReady';
      payload: {
        session_id: string;
        transcript: string;
        engine: string;
        duration_sec: number;
      };
    }
  | {
      type: 'DictationInserted';
      payload: {
        session_id: string;
        inserted_text: string;
        method: string;
        metrics: VoiceLatencyMetrics;
      };
    }
  | {
      type: 'AssistantActionStarted';
      payload: {
        session_id: string;
        action_text: string;
        is_deterministic: boolean;
      };
    }
  | {
      type: 'AssistantActionCompleted';
      payload: {
        session_id: string;
        action_text: string;
        result_summary: string;
        duration_ms: number;
      };
    }
  | {
      type: 'Cancelled';
      payload: {
        session_id: string;
        reason: string;
      };
    }
  | {
      type: 'Error';
      payload: {
        session_id?: string;
        error: string;
      };
    };
