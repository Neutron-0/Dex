// DEV/TEST-ONLY Browser Mock Fallbacks (NEVER bundled into production builds).
// Loaded lazily by `tauriBridge.ts` only during `vite dev` or `npm test`.

const mockSnippets = new Map<string, string>();
const mockReplacements = new Map<string, string>();
let mockRetention = 'week';

// In-memory mock state for web browser dev testing.
// Shapes MUST match the Rust serde contracts (types/execution.ts):
// ExecutionSummary {id, goal, status, created_at_ms, duration_ms,
// step_count, has_error} — enforced by a shape test in frontend.test.mts.
let mockExecutionCounter = 1;
interface MockConversation {
  id: string;
  title: string;
  pinned: boolean;
  archived: boolean;
  created_at_ms: number;
  updated_at_ms: number;
}
interface MockConversationMessage {
  id: string;
  conversation_id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp_ms: number;
  execution_id?: string | null;
  status?: string | null;
  steps_json?: string | null;
}
const mockConversations = new Map<string, MockConversation>();
const mockConversationMessages = new Map<string, MockConversationMessage[]>();
let mockConvCounter = 1;
const mockHistory = [
  {
    id: 'exec_demo_1',
    goal: 'Analyze workspace structure and check system health',
    status: 'completed' as const,
    created_at_ms: Date.now() - 3600000,
    duration_ms: 3200,
    step_count: 3,
    has_error: false,
  },
];

export async function mockInvoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  // --- Browser Mock Fallback Implementation ---
  // Never log raw args: they routinely contain API keys.
  console.info(`[Browser Dev Mock] Executing IPC command: '${cmd}'`);

  switch (cmd) {
    case 'start_execution': {
      const goal = (args.goal as string) || 'Synthesize task plan';
      const execId = `exec_browser_${mockExecutionCounter++}`;
      return execId as unknown as T;
    }

    case 'get_execution': {
      const execId = (args.executionId as string) || 'exec_1';
      const now = Date.now();
      return {
        id: execId,
        created_at_ms: now - 3200,
        updated_at_ms: now,
        goal: 'Analyze workspace and monitor system resources',
        status: 'completed',
        current_plan: null,
        plan_history: [],
        active_step_id: null,
        final_answer: 'All subsystems operational.',
        error: null,
        steps: [
          {
            id: 'step_1',
            step_number: 1,
            plan_version: 1,
            intent: 'Inspect system statistics and resource pressure',
            thought: 'Query Win32 kernel metrics first.',
            tool_name: 'get_system_stats',
            tool_arguments: {},
            dependencies: [],
            observation_summary: 'CPU: 12.4% across 16 cores | RAM: 14.2 / 31.9 GB (44%) | Battery: 100% (Plugged)',
            payload_ref: null,
            status: 'success',
            requires_approval: false,
            started_at_ms: now - 3000,
            completed_at_ms: now - 2900,
            error: null,
          },
          {
            id: 'step_2',
            step_number: 2,
            plan_version: 1,
            intent: 'Query active workspace context and foreground window',
            thought: 'Context snapshot after stats.',
            tool_name: 'get_context_snapshot',
            tool_arguments: {},
            dependencies: [{ prerequisite_step_id: 'step_1', dependency_type: 'control_flow' }],
            observation_summary: 'Foreground: code.exe (Dex — VS Code) | Git: branch main @ 3df9324',
            payload_ref: null,
            status: 'success',
            requires_approval: false,
            started_at_ms: now - 2800,
            completed_at_ms: now - 2700,
            error: null,
          },
          {
            id: 'step_3',
            step_number: 3,
            plan_version: 1,
            intent: 'Summarize system readiness and assistant status',
            thought: 'Synthesize findings.',
            tool_name: 'summarize',
            tool_arguments: {},
            dependencies: [{ prerequisite_step_id: 'step_2', dependency_type: 'control_flow' }],
            observation_summary: 'CPU, memory, and battery metrics look healthy.',
            payload_ref: null,
            status: 'success',
            requires_approval: false,
            started_at_ms: now - 2600,
            completed_at_ms: now - 2500,
            error: null,
          },
        ],
      } as unknown as T;
    }

    case 'get_execution_history':
      return mockHistory as unknown as T;

    case 'cancel_execution':
    case 'approve_step':
    case 'pause_execution':
    case 'resume_execution':
      return true as unknown as T;

    case 'start_execution_dry_run': {
      // Mirror start_execution: the store simulates progression itself in
      // browser mode; without this case the dry-run invoke threw and the
      // preview marked every dry run failed.
      const goal = (args.goal as string) || 'Synthesize task plan';
      void goal;
      const execId = `exec_browser_${mockExecutionCounter++}`;
      return execId as unknown as T;
    }

    case 'get_app_settings':
      // Shape mirrors Rust `AppSettings` (every field with a serde default
      // is present, including the DTO-only `has_api_key` flag).
      return {
        llama_binary_path: 'llama-server',
        llama_model_path: '',
        llama_mmproj_path: '',
        llama_port: 8080,
        llama_ctx_size: 8192,
        llama_gpu_layers: 99,
        model: 'Holo3.1-4B',
        base_url: 'http://127.0.0.1:8080/v1',
        persona: '',
        auto_start: false,
        voice_language: 'en-us',
        hotkey: 'Ctrl+Shift+D',
        voice_hotkey: 'Ctrl+Shift+V',
        wake_word_enabled: true,
        wake_word_muted: false,
        wake_word_mute_hotkey: 'Ctrl+Shift+M',
        max_autonomous_tier: 'tier2',
        require_plan_approval: false,
        telegram_bot_token: '',
        has_telegram_token: false,
        telegram_chat_id: '',
        mcp_servers: [],
      } as unknown as T;

    case 'save_app_settings':
      return undefined as unknown as T;

    case 'get_system_stats':
      return {
        cpu_usage_pct: 8.5,
        memory_used_mb: 14200,
        memory_total_mb: 32768,
        battery_pct: 100,
        is_charging: true,
        cpu_temp_c: 52,
      } as unknown as T;

    case 'list_desktop_windows':
      return [
        { title: 'Dex — Ambient Assistant', hwnd: 100, minimized: false, process_name: 'dex.exe', pid: 1000 },
        { title: 'main.rs — Dex (Workspace) — Visual Studio Code', hwnd: 101, minimized: false, process_name: 'code.exe', pid: 1042 },
        { title: 'YouTube — Opera GX', hwnd: 102, minimized: false, process_name: 'opera.exe', pid: 4936 },
        { title: 'PowerShell', hwnd: 103, minimized: true, process_name: 'windowsterminal.exe', pid: 2048 },
      ] as unknown as T;

    case 'get_timeline_snapshot':
      return [
        {
          id: 'act_mock_1',
          timestamp_ms: Date.now() - 60000,
          source: 'dex_execution',
          title: 'System Startup',
          summary: 'Dex assistant initialized in Local-First mode',
          severity: 'info',
          status: 'completed',
          correlation: {},
          occurrences: 1,
        },
        {
          id: 'act_mock_2',
          timestamp_ms: Date.now() - 15000,
          source: 'dex_execution',
          title: 'Acoustic Model Warmup',
          summary: 'Vosk offline speech recognition engine preloaded (40MB)',
          severity: 'success',
          status: 'completed',
          correlation: {},
          occurrences: 1,
        },
      ] as unknown as T;

    case 'clear_timeline':
      return undefined as unknown as T;

    case 'get_attention_diagnostics':
      // Shape mirrors Rust `DiagnosticSnapshot` / `DecisionExplanation`:
      // `chosen_action` is the internally tagged decision ({type: ...}).
      return {
        total_activities_processed: 24,
        total_notifications_suppressed: 6,
        current_state: 'idle',
        current_mode: 'normal',
        recent_decisions: [
          {
            activity_id: 'act_mock_2',
            chosen_action: { type: 'SpeechBubble', text: 'Task completed' },
            reason: 'Task completed; ambient speech bubble',
            mode_applied: 'normal',
            cooldown_active: false,
            timestamp_ms: Date.now(),
          },
        ],
      } as unknown as T;

    case 'set_attention_mode':
      return undefined as unknown as T;

    case 'get_agent_sessions':
      // Shape mirrors Rust `AgentSession`: the status is an object with a
      // `state` field (the old mock omitted it and crashed the view).
      return [
        {
          id: 'session_mock_1',
          agent_type: 'cursor',
          workspace: 'C:\\vault\\Dex',
          status: {
            state: 'idle',
            confidence: 0.95,
            last_evidence: null,
          },
          task: 'Dex True Assistant Expansion codebase development',
          started_at: new Date(Date.now() - 60000).toISOString(),
          last_activity: new Date().toISOString(),
        },
      ] as unknown as T;

    case 'detect_agent_installations':
      // Shape mirrors Rust `AgentInstallation`.
      return [
        {
          agent_type: 'cursor',
          is_installed: true,
          executable_path: 'C:\\Users\\User\\AppData\\Local\\Programs\\cursor\\Cursor.exe',
          log_path: null,
          version: '0.48.0',
        },
        {
          agent_type: 'claude_code',
          is_installed: true,
          executable_path: 'C:\\Users\\User\\AppData\\Roaming\\npm\\claude.cmd',
          log_path: null,
          version: null,
        },
      ] as unknown as T;

    case 'get_privacy_policy':
      return {
        allow_audio_capture: true,
        allow_screen_capture: true,
        allow_window_inspection: true,
        allow_clipboard_read: true,
        allow_selected_text: true,
        allow_workspace_inspection: true,
        allow_agent_observation: true,
        allow_cloud_egress: false,
        allow_telemetry: false,
        local_only_mode: true,
        allow_bridge_actuation: false,
        max_egress_sensitivity: 'public',
        retention_days: 7,
      } as unknown as T;

    case 'update_privacy_policy':
      return undefined as unknown as T;

    case 'get_onboarding_status':
      return { is_completed: true, completed_at: new Date().toISOString(), current_step: 6, default_provider: 'llama-server' } as unknown as T;

    case 'get_environment_report':
      return {
        audio_device_available: true,
        audio_device_name: 'Mock Microphone',
        hotkeys_registered: true,
        vosk_model_ready: true,
        vosk_model_path: 'models/vosk-model-small-en-us-0.15',
        providers: [],
        effective_capabilities: {
          dictation_available: true,
          voice_assistant_available: true,
          local_planning_available: true,
          cloud_planning_available: false,
          agent_monitoring_available: true,
          screen_tools_available: true,
          offline_guaranteed: true,
        },
        cursor_detected: true,
        claude_detected: false,
      } as unknown as T;

    case 'get_context_snapshot':
      // Shape mirrors Rust `ContextSnapshot`: flat `workspace` object,
      // top-level `window_title`, `id` and `ttl_seconds`.
      return {
        id: 'ctx_mock_1',
        foreground_app: {
          process_name: 'code.exe',
          executable_path: 'C:\\Program Files\\Microsoft VS Code\\Code.exe',
          process_id: 1042,
          window_class: 'Chrome_WidgetWin_1',
          window_title: 'main.rs - Dex (Workspace)',
        },
        window_title: 'main.rs - Dex (Workspace)',
        workspace: {
          root_path: 'C:\\vault\\Dex',
          project_name: 'Dex',
          git_branch: 'main',
          is_git_repo: true,
        },
        selected_text: null,
        screen_thumbnail_base64: null,
        captured_at_utc: new Date().toISOString(),
        ttl_seconds: 5,
      } as unknown as T;

    case 'get_personalization_profile':
      return {
        app_mappings: [
          { process_name: 'code.exe', dev_case_mode: 'camel_case' },
          { process_name: 'windowsterminal.exe', dev_case_mode: 'snake_case' },
        ],
        default_casing: 'auto',
        auto_minimize_hud_after_dictation: false,
        preferred_voice_tone: 'neutral',
        updated_at_utc: new Date().toISOString(),
      } as unknown as T;

    case 'list_models':
      return [
        {
          id: 'vosk-small-en-us',
          name: 'Vosk Small English',
          category: 'asr',
          size_mb: 40,
          description: 'Ultra-fast offline acoustic model (< 50MB RAM)',
          filename: 'vosk-model-small-en-us-0.15.zip',
          download_url: 'https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip',
          is_active: true,
          status: { status: 'installed', details: { local_path: 'models/vosk-model-small-en-us-0.15', size_bytes: 42_000_000 } },
        },
        {
          id: 'vosk-en-us-0.22',
          name: 'Vosk Large Technical',
          category: 'asr',
          size_mb: 1800,
          description: 'High accuracy technical transcription',
          filename: 'vosk-model-en-us-0.22.zip',
          download_url: 'https://alphacephei.com/vosk/models/vosk-model-en-us-0.22.zip',
          is_active: false,
          status: { status: 'not_installed' },
        },
        {
          id: 'whisper-base-en-ggml',
          name: 'Whisper GGML Base',
          category: 'asr',
          size_mb: 148,
          description: 'Quantized Whisper.cpp model',
          filename: 'ggml-base.en.bin',
          download_url: 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin',
          is_active: false,
          status: { status: 'not_installed' },
        },
        {
          id: 'minicpm-v-2_6',
          name: 'MiniCPM-V 2.6 Desk Companion',
          category: 'vision',
          size_mb: 5800,
          description: 'Local multimodal visual companion',
          filename: 'minicpm-v-2_6.gguf',
          download_url: 'https://huggingface.co/openbmb/MiniCPM-V-2_6-gguf/resolve/main/minicpm-v-2_6.gguf',
          is_active: false,
          status: { status: 'not_installed' },
        },
      ] as unknown as T;

    case 'set_active_model':
    case 'warmup_model':
      return 'Model successfully warmed up' as unknown as T;

    case 'get_proactive_suggestions':
      return [
        {
          id: 'sug_welcome',
          title: 'Quick PC check-in',
          description: 'Review your current CPU, memory, and open desktop windows.',
          source: 'execution',
          action_goal: 'Check system statistics and active windows',
          urgency: 'low',
          created_at_utc: new Date().toISOString(),
          ttl_seconds: 300,
        },
      ] as unknown as T;

    case 'dismiss_suggestion':
      return true as unknown as T;

    case 'accept_suggestion':
      return 'Check system statistics and active windows' as unknown as T;

    case 'get_pet_state':
      return {
        mood: 'happy',
        speech_bubble: 'Dex is ready! How can I assist you?',
        last_reaction_utc: new Date().toISOString(),
      } as unknown as T;

    case 'set_pet_mood':
    case 'set_pet_speech_bubble':
      return undefined as unknown as T;

    case 'get_voice_state':
      // Rust returns the `VoiceState` enum as a plain string.
      return 'idle' as unknown as T;

    case 'start_dictation':
    case 'start_assistant':
    case 'stop_dictation':
    case 'cancel_dictation':
      return undefined as unknown as T;

    case 'get_dictionary':
      return ['async', 'await', 'Tauri', 'Zustand', 'React', 'TypeScript', 'Rust'] as unknown as T;

    case 'add_dictionary_term':
    case 'remove_dictionary_term':
      return undefined as unknown as T;

    case 'get_language_profile':
      return {
        dev_case_mode: 'auto',
        remove_fillers: true,
        spoken_punctuation: true,
        auto_capitalize: true,
        language: 'en',
      } as unknown as T;

    case 'update_language_profile':
      return undefined as unknown as T;

    case 'resolve_feature_flags':
      return {
        dictation_enabled: true,
        assistant_enabled: true,
        coding_agent_observation: true,
        cloud_egress_permitted: false,
      } as unknown as T;

    case 'complete_onboarding':
    case 'reset_onboarding':
      return undefined as unknown as T;

    case 'invalidate_context':
      return undefined as unknown as T;

    case 'update_personalization_profile':
    case 'set_app_style_mapping':
      return undefined as unknown as T;

    case 'download_model':
    case 'cancel_model_download':
      return undefined as unknown as T;

    case 'get_payload':
      return {
        summary: 'Payload data preview',
        data: { example: 'Observation payload data for step' },
      } as unknown as T;

    case 'get_bridge_token_status':
      return { has_goal_token: false, has_read_token: false } as unknown as T;

    case 'generate_bridge_token':
      return 'dex_00000000000000000000000000000000' as unknown as T;

    case 'revoke_bridge_token':
      return undefined as unknown as T;

    case 'get_memories':
      return [
        { key: 'user_preferred_theme', value: 'dark obsidian glass' },
        { key: 'default_editor', value: 'VS Code' },
      ] as unknown as T;

    case 'remember_memory':
    case 'forget_memory':
      return undefined as unknown as T;

    case 'list_skills':
      return [
        {
          id: 'lock_pc',
          name: 'Lock PC',
          description: 'Locks the Windows workstation immediately',
          triggers: ['lock pc', 'lock computer', 'lock screen'],
          script_path: 'skills/presets/lock_pc.ps1',
          script_type: 'powershell',
          created_by: 'preset',
          created_at_ms: Date.now(),
          last_executed_ms: Date.now(),
          execution_count: 5,
          is_favorite: true,
        },
        {
          id: 'sleep_pc',
          name: 'Sleep PC',
          description: 'Puts the computer into low-power sleep mode',
          triggers: ['sleep pc', 'sleep', 'put pc to sleep'],
          script_path: 'skills/presets/sleep_pc.ps1',
          script_type: 'powershell',
          created_by: 'preset',
          created_at_ms: Date.now(),
          last_executed_ms: null,
          execution_count: 0,
          is_favorite: true,
        },
      ] as unknown as T;

    case 'execute_skill':
      return {
        skill_id: (args.skillId as string) || 'lock_pc',
        success: true,
        exit_code: 0,
        stdout: 'Executed in browser mock environment',
        stderr: '',
        duration_ms: 12,
      } as unknown as T;

    case 'read_skill_code':
      return 'rundll32.exe user32.dll,LockWorkStation' as unknown as T;

    case 'learn_new_skill':
    case 'self_engineer_skill':
      return {
        id: 'learned_custom_skill',
        name: (args.name as string) || 'Learned Skill',
        description: 'Self-engineered skill',
        triggers: ['custom trigger'],
        script_path: 'skills/custom/learned_custom_skill.ps1',
        script_type: 'powershell',
        created_by: 'self_engineered',
        created_at_ms: Date.now(),
        last_executed_ms: null,
        execution_count: 0,
        is_favorite: false,
      } as unknown as T;

    case 'validate_provider': {
      const key = String(args.apiKey ?? '').trim();
      const provider = String(args.provider ?? 'llama-server');
      const baseUrl = String(args.baseUrl ?? 'http://127.0.0.1:8080/v1');
      if (provider !== 'ollama' && !key) {
        return {
          status: 'not_configured',
          message: 'No API key configured. Paste a key, then validate to discover available models.',
          latency_ms: 0,
          http_status: null,
          models: [],
          provider,
          base_url: baseUrl,
        } as unknown as T;
      }
      return {
        status: 'authenticated',
        message: 'Authenticated. 4 model(s) discovered from the provider catalogue. (Browser mock)',
        latency_ms: 42,
        http_status: 200,
        models: [
          { id: 'llama-3.3-70b-versatile', name: 'llama-3.3-70b-versatile', context_length: 131072, capabilities: ['chat', 'tool_calling'], owned_by: 'Meta' },
          { id: 'llama-3.1-8b-instant', name: 'llama-3.1-8b-instant', context_length: 131072, capabilities: ['chat', 'tool_calling'], owned_by: 'Meta' },
          { id: 'whisper-large-v3', name: 'whisper-large-v3', capabilities: ['speech_to_text'], owned_by: 'OpenAI' },
          { id: 'whisper-large-v3-turbo', name: 'whisper-large-v3-turbo', capabilities: ['speech_to_text'], owned_by: 'OpenAI' },
        ],
        provider,
        base_url: baseUrl,
      } as unknown as T;
    }

    case 'fetch_available_models': {
      const validation = await mockInvoke<{ models: unknown[] }>('validate_provider', args);
      return validation.models as unknown as T;
    }

    case 'test_model_connection': {
      const model = String(args.model ?? '').trim();
      if (!model) {
        return { success: false, latency_ms: 0, message: 'No model selected.' } as unknown as T;
      }
      return { success: true, latency_ms: 37, message: `Verified model '${model}' successfully (37ms): pong (Browser mock)` } as unknown as T;
    }

    case 'tts_status':
      return { piper_available: false, piper_path: null, piper_voices: [], sapi_available: true } as unknown as T;

    case 'speak_native_tts':
    case 'stop_native_tts':
      return undefined as unknown as T;

    case 'list_native_voices':
      return [
        { id: 'Microsoft David Desktop', name: 'David (US Male)', gender: 'Male', lang: 'en-US', description: 'Deep male' },
        { id: 'Microsoft Hazel Desktop', name: 'Hazel (UK Female)', gender: 'Female', lang: 'en-GB', description: 'British female' },
        { id: 'Microsoft Zira Desktop', name: 'Zira (US Female)', gender: 'Female', lang: 'en-US', description: 'US female' },
      ] as unknown as T;

    case 'run_preflight':
      return {
        status: 'ok',
        generated_at: new Date().toISOString(),
        checks: [
          { id: 'os', label: 'Operating system', status: 'ok', detail: 'browser preview' },
          { id: 'ram', label: 'System memory', status: 'warn', detail: 'unknown in browser', advice: 'Run the desktop build for real diagnostics.' },
        ],
      } as unknown as T;

    case 'get_log_directory':
      return '%APPDATA%\\Dex\\logs' as unknown as T;

    case 'open_log_directory':
      return undefined as unknown as T;

    case 'export_user_data':
      return '%USERPROFILE%\\Documents\\Dex-export-preview' as unknown as T;

    case 'delete_user_data':
      return undefined as unknown as T;

    case 'test_llm_connection':
      // Honest preview behavior: there is no backend in browser preview, so
      // a connection test must not claim success (previously this command
      // was unhandled and returned undefined, which the wizard treated as a
      // successful validation of any API key). The wizard's contract here
      // is string-on-success / throw-on-failure.
      throw new Error('Browser preview: no backend available to test the connection. Use the desktop app.');

    case 'llama_server_status':
    case 'stop_llama_server':
      return {
        running: false,
        healthy: false,
        pid: null,
        port: 8080,
        base_url: 'http://127.0.0.1:8080/v1',
        binary_path: 'llama-server',
        model_path: '',
        mmproj_path: '',
        ctx_size: 8192,
        gpu_layers: 99,
        restarts: 0,
        last_error: null,
      } as unknown as T;

    case 'start_llama_server':
    case 'restart_llama_server':
      throw new Error('Browser preview: llama-server can only be started in the desktop app.');

    case 'list_scheduled_tasks':
    case 'list_routines':
      return [] as unknown as T;

    case 'save_routine': {
      const a = (args ?? {}) as Record<string, unknown>;
      return {
        id: String(a.id ?? 'routine_preview_1'),
        name: String(a.name ?? 'Routine'),
        trigger_type: String(a.triggerType ?? 'manual'),
        trigger_value: String(a.triggerValue ?? ''),
        goal: String(a.goal ?? ''),
        run_count: 0,
        created_at_ms: Date.now(),
      } as unknown as T;
    }

    case 'delete_routine':
      return true as unknown as T;

    case 'run_routine':
      return 'exec_browser_routine_1' as unknown as T;

    case 'create_scheduled_task': {
      const a = (args ?? {}) as Record<string, unknown>;
      return {
        id: 'sched_preview_1',
        name: String(a.name ?? 'Task'),
        goal: String(a.goal ?? ''),
        interval_secs: Number(a.intervalSecs ?? 3600),
        enabled: true,
        last_run_ms: null,
        next_run_ms: Date.now() + 3600000,
        created_at_ms: Date.now(),
      } as unknown as T;
    }

    case 'delete_scheduled_task':
      return true as unknown as T;

    case 'toggle_scheduled_task': {
      const a = (args ?? {}) as Record<string, unknown>;
      return {
        id: String(a.id ?? 'sched_preview_1'),
        name: 'Task',
        goal: '',
        interval_secs: 3600,
        enabled: Boolean(a.enabled),
        last_run_ms: null,
        next_run_ms: Date.now() + 3600000,
        created_at_ms: Date.now(),
      } as unknown as T;
    }

    case 'clear_memories':
      return 0 as unknown as T;

    case 'list_mcp_tools':
      return [] as unknown as T;

    case 'get_wake_word_status':
      return { enabled: true, muted: false, hotkey: 'Ctrl+Shift+M' } as unknown as T;

    case 'toggle_wake_word_mute':
      return false as unknown as T;

    case 'barge_in_stop':
    case 'kill_switch_stop':
    case 'unload_parakeet_model':
    case 'cancel_parakeet_download':
    case 'cancel_cleanup_download':
    case 'clear_dictation_history':
      return undefined as unknown as T;

    case 'add_dictation_snippet': {
      const cue = String(args.cue ?? '').trim().toLowerCase();
      const expansion = String(args.expansion ?? '');
      if (!cue) throw new Error('Snippet cue must not be empty');
      mockSnippets.set(cue, expansion);
      return undefined as unknown as T;
    }

    case 'remove_dictation_snippet': {
      const cue = String(args.cue ?? '').trim().toLowerCase();
      mockSnippets.delete(cue);
      return undefined as unknown as T;
    }

    case 'list_dictation_snippets':
      return Object.fromEntries(mockSnippets.entries()) as unknown as T;

    case 'add_dictation_replacement': {
      const from = String(args.from ?? '').trim().toLowerCase();
      const to = String(args.to ?? '').trim();
      if (!from) throw new Error('Replacement source must not be empty');
      mockReplacements.set(from, to);
      return undefined as unknown as T;
    }

    case 'remove_dictation_replacement': {
      const from = String(args.from ?? '').trim().toLowerCase();
      mockReplacements.delete(from);
      return undefined as unknown as T;
    }

    case 'list_dictation_replacements':
      return Object.fromEntries(mockReplacements.entries()) as unknown as T;

    case 'list_audio_input_devices':
      return [
        { name: 'Mock Microphone (DEV ONLY)', is_default: true },
      ] as unknown as T;

    case 'check_hotkey_conflicts':
      return [] as unknown as T;

    case 'detect_local_paths':
      return {
        llama_binary_path: null,
        llama_model_path: null,
        llama_mmproj_path: null,
        vosk_model_path: null,
        models_root_dir: '',
      } as unknown as T;

    case 'list_speech_models':
      return [
        {
          id: 'parakeet_unified_en',
          display_name: 'Parakeet Unified EN (0.6B Q8_0)',
          family: 'Parakeet',
          languages: 'English',
          approx_size_mb: 697,
          license: 'CC-BY-4.0',
          supports_streaming: false,
          installed: false,
        },
      ] as unknown as T;

    case 'import_custom_asr_model':
      return {
        id: 'custom_mock',
        display_name: 'Custom Mock Model',
        family: 'Custom',
        languages: 'Custom',
        approx_size_mb: 1,
        license: 'User-supplied',
        supports_streaming: false,
        installed: true,
      } as unknown as T;

    case 'switch_speech_model':
      return String(args.modelId ?? 'parakeet_unified_en') as unknown as T;

    case 'get_output_pipeline':
      return {
        default_steps: [
          { kind: 'replacements', enabled: true, approved: true },
          { kind: 'builtin_cleanup', enabled: true, approved: true },
          { kind: 'user_script', enabled: false, approved: false },
          { kind: 'holo_polish', enabled: false, approved: true },
        ],
        app_overrides: {},
      } as unknown as T;

    case 'save_output_pipeline':
    case 'clear_screenshot_history':
      return undefined as unknown as T;

    case 'get_screenshot_history':
      return { enabled: false, items: [] } as unknown as T;

    case 'set_screenshot_history_enabled':
      return Boolean(args.enabled) as unknown as T;

    case 'delete_screenshot_history_item':
    case 'delete_meeting':
      return true as unknown as T;

    case 'get_screen_recording_status':
      return { recording: false, note_count: 0 } as unknown as T;

    case 'start_screen_recording':
      return { recording: true, kind: String(args.kind ?? 'screen'), session_id: 'rec_mock', note_count: 0 } as unknown as T;

    case 'stop_screen_recording':
      return { recording: false, note_count: 0 } as unknown as T;

    case 'get_meeting_status':
      return { recording: false, consent_confirmed: false } as unknown as T;

    case 'list_meetings':
      return [] as unknown as T;

    case 'capture_screenshot':
    case 'save_edited_screenshot':
      return { id: 'cap_mock', path: '', mode: String(args.mode ?? 'edited'), width: 640, height: 360, created_at_ms: Date.now() } as unknown as T;

    case 'ocr_screen_region':
      return 'OCR mock result (DEV ONLY)' as unknown as T;

    case 'save_annotation_package':
      return { id: 'ann_mock', created_at_ms: Date.now(), transcript: '', frame_paths: [], strokes_json: '[]', manifest_path: 'mock.dexannotation' } as unknown as T;

    case 'start_meeting_recording':
      return { recording: true, meeting_id: 'mtg_mock', title: String(args.title ?? 'Meeting'), started_at_ms: Date.now(), consent_confirmed: true } as unknown as T;

    case 'stop_meeting_recording':
    case 'transcribe_media_file':
    case 'update_meeting_notes':
      return { id: 'mtg_mock', title: 'Mock Meeting', created_at_ms: Date.now(), duration_ms: 0, segments: [], notes: '' } as unknown as T;

    case 'download_parakeet_model':
      if (!args.confirmed) throw new Error('Download requires confirmation');
      return {
        id: String(args.modelId ?? 'parakeet_unified_en'),
        display_name: 'Parakeet Unified English (0.6B Q8_0)',
        installed: true,
        path: '',
        bytes: 731357568,
        size_mb: 697,
        sha256: '4b50b6dd862bf6e346929aaf4f5eaacec003bfa3f56462d6c874b41ef2f38795',
        license: 'CC-BY-4.0',
        download_url: '',
        loaded: false,
        active_backend: 'unloaded',
      } as unknown as T;

    case 'download_cleanup_model':
      if (!args.confirmed) throw new Error('Download requires confirmation');
      return {
        installed: true,
        path: '',
        bytes: 26975342,
        size_mb: 25,
        sha256: 'e8e468e3e36b45a0c62f6aab136a49ecb0de451e43690f02bffe5303140c42ce',
        license: 'Apache-2.0',
        download_url: '',
        loaded: false,
      } as unknown as T;

    case 'get_parakeet_status':
      return {
        id: 'parakeet_unified_en',
        display_name: 'Parakeet Unified English (0.6B Q8_0)',
        installed: false,
        path: '',
        bytes: 731357568,
        size_mb: 697,
        sha256: '4b50b6dd862bf6e346929aaf4f5eaacec003bfa3f56462d6c874b41ef2f38795',
        license: 'CC-BY-4.0',
        download_url: '',
        loaded: false,
        active_backend: 'unloaded',
      } as unknown as T;

    case 'get_cleanup_model_status':
      return {
        installed: false,
        path: '',
        bytes: 26975342,
        size_mb: 25,
        sha256: 'e8e468e3e36b45a0c62f6aab136a49ecb0de451e43690f02bffe5303140c42ce',
        license: 'Apache-2.0',
        download_url: '',
        loaded: false,
      } as unknown as T;

    case 'search_dictation_history':
      return [] as unknown as T;

    case 'set_dictation_history_retention':
      mockRetention = String(args.retention ?? 'week');
      return mockRetention as unknown as T;

    case 'paste_last_dictation':
      return '' as unknown as T;

    case 'get_action_log':
    case 'get_pending_approvals':
      return [] as unknown as T;

    case 'list_conversations': {
      const includeArchived = Boolean(args.includeArchived);
      const list = Array.from(mockConversations.values())
        .filter((c) => includeArchived || !c.archived)
        .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.updated_at_ms - a.updated_at_ms)
        .map((c) => {
          const msgs = mockConversationMessages.get(c.id) ?? [];
          const last = msgs[msgs.length - 1];
          return {
            ...c,
            message_count: msgs.length,
            preview: last ? last.content.slice(0, 100) : null,
          };
        });
      return list as unknown as T;
    }

    case 'create_conversation': {
      const now = Date.now();
      const id = (args.id as string) || `conv_mock_${mockConvCounter++}`;
      const rawTitle = ((args.title as string) || '').trim();
      const conv: MockConversation = {
        id,
        title: rawTitle || 'New conversation',
        pinned: false,
        archived: false,
        created_at_ms: now,
        updated_at_ms: now,
      };
      mockConversations.set(id, conv);
      mockConversationMessages.set(id, []);
      return { ...conv, message_count: 0, preview: null } as unknown as T;
    }

    case 'get_conversation': {
      const id = args.id as string;
      const conv = mockConversations.get(id);
      if (!conv) return null as unknown as T;
      const messages = mockConversationMessages.get(id) ?? [];
      const last = messages[messages.length - 1];
      return {
        conversation: {
          ...conv,
          message_count: messages.length,
          preview: last ? last.content.slice(0, 100) : null,
        },
        messages,
      } as unknown as T;
    }

    case 'rename_conversation': {
      const id = args.id as string;
      const title = ((args.title as string) || '').trim();
      if (!title) throw new Error('Conversation title cannot be empty');
      const conv = mockConversations.get(id);
      if (!conv) throw new Error(`Conversation '${id}' not found`);
      conv.title = title;
      conv.updated_at_ms = Date.now();
      return undefined as unknown as T;
    }

    case 'pin_conversation': {
      const id = args.id as string;
      const conv = mockConversations.get(id);
      if (!conv) throw new Error(`Conversation '${id}' not found`);
      conv.pinned = Boolean(args.pinned);
      return undefined as unknown as T;
    }

    case 'archive_conversation': {
      const id = args.id as string;
      const conv = mockConversations.get(id);
      if (!conv) throw new Error(`Conversation '${id}' not found`);
      conv.archived = Boolean(args.archived);
      return undefined as unknown as T;
    }

    case 'delete_conversation': {
      const id = args.id as string;
      mockConversations.delete(id);
      mockConversationMessages.delete(id);
      return undefined as unknown as T;
    }

    case 'upsert_conversation_message': {
      const conversationId = args.conversationId as string;
      const message = args.message as Omit<MockConversationMessage, 'conversation_id'>;
      const conv = mockConversations.get(conversationId);
      if (conv) {
        conv.updated_at_ms = Math.max(conv.updated_at_ms, message.timestamp_ms);
      }
      const list = mockConversationMessages.get(conversationId) ?? [];
      const full: MockConversationMessage = { ...message, conversation_id: conversationId };
      const idx = list.findIndex((m) => m.id === full.id);
      if (idx >= 0) {
        list[idx] = full;
      } else {
        list.push(full);
      }
      mockConversationMessages.set(conversationId, list);
      return undefined as unknown as T;
    }

    case 'show_main_window':
    case 'hide_pet_window':
    case 'pet_drag_start':
    case 'pet_drag_end':
      return undefined as unknown as T;

    default:
      // Fail loud instead of fake-succeeding with undefined: callers that
      // treat a resolved promise as success (validation, saves, deletes)
      // silently proceeded on unhandled commands in preview.
      throw new Error(`[Browser Dev Mock] Unhandled IPC command '${cmd}' (no mock case implemented)`);
  }
}
