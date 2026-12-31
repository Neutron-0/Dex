// Dev-only preview fixtures for headless visual inspection.
// Dynamically imported behind `if (import.meta.env.DEV)` — excluded from production builds.

import { useChatStore } from '../stores/chatStore';
import { useExecutionStore } from '../stores/executionStore';
import { useVoiceStore } from '../stores/voiceStore';
import { useOnboardingStore } from '../stores/onboardingStore';
import { useConversationStore } from '../stores/conversationStore';

export function applyDevPreviewState(preview: string): void {
  const now = Date.now();

  if (preview === 'chat-tools') {
    useChatStore.setState({
      messages: [
        {
          id: 'p-1',
          role: 'user',
          content:
            'Inspect the latest Windows CI failure logs for src-tauri and summarize which crate or linker flag broke, including the exact command to reproduce locally.',
          timestamp: now - 120000,
        },
        {
          id: 'p-2',
          role: 'assistant',
          content:
            'The build failed during Vulkan shader compilation because `spirv-headers` was missing from `CMAKE_PREFIX_PATH` on the fresh runner.\n\n```powershell\nvcpkg install spirv-headers:x64-windows\ncargo check --manifest-path src-tauri/Cargo.toml --lib\n```\n\nAdding `actions/cache@v4` for `C:\\vcpkg\\installed\\x64-windows` prevents re-downloading it on subsequent runs.',
          timestamp: now - 90000,
          status: 'completed',
          steps: [
            {
              stepNumber: 1,
              intent: 'Read latest GitHub Actions failure log',
              toolName: 'fetch_ci_log',
              status: 'success',
              observation: 'Read 1,428 lines from run 52916447589.',
            },
            {
              stepNumber: 2,
              intent: 'Check vcpkg manifest and windows-ci.yml',
              toolName: 'read_file',
              status: 'success',
              observation: 'Confirmed spirv-headers:x64-windows was not cached.',
            },
          ],
        },
      ],
    });
    return;
  }

  if (preview === 'approval') {
    useChatStore.setState({
      messages: [
        {
          id: 'p-a1',
          role: 'user',
          content: 'Clean up old temporary build logs under C:\\vault\\Dex\\target\\logs before archiving.',
          timestamp: now - 40000,
        },
      ],
    });
    useExecutionStore.setState({
      status: 'waiting_approval',
      isExecuting: true,
      error: null,
      currentExecution: {
        id: 'exec-preview-approval',
        goal: 'Delete C:\\vault\\Dex\\target\\logs\\stale-2026-12-01.log',
        created_at_ms: now - 15000,
        updated_at_ms: now - 5000,
        status: 'waiting_approval',
        plan_history: [],
        dry_run: false,
        steps: [
          {
            id: 'step-del-1',
            step_number: 1,
            plan_version: 1,
            intent: 'Delete C:\\vault\\Dex\\target\\logs\\stale-2026-12-01.log (42.8 MB)',
            thought: 'File is older than 14 days and outside source tree.',
            tool_name: 'delete_file',
            dependencies: [],
            status: 'waiting_approval',
            requires_approval: true,
            started_at_ms: now - 5000,
          },
        ],
      },
    });
    return;
  }

  if (preview === 'error') {
    useExecutionStore.setState({
      status: 'failed',
      isExecuting: false,
      error: 'llama-server exited with code 1. Check model path in Settings > Assistant.',
    });
    useChatStore.setState({
      messages: [
        {
          id: 'p-e1',
          role: 'user',
          content: 'Summarize the PDF in Documents/quarterly-report-2026-Q4-final.pdf',
          timestamp: now - 30000,
        },
        {
          id: 'p-e2',
          role: 'system',
          content: 'Could not start task: llama-server is unreachable on http://127.0.0.1:8080/v1. Start the local server in Settings > Assistant.',
          timestamp: now - 25000,
        },
      ],
    });
    return;
  }

  if (preview === 'offline') {
    useExecutionStore.setState({
      status: 'idle',
      isExecuting: false,
      error: 'Model offline — Holo3.1-4B GGUF not loaded. Open Settings > Assistant to start llama-server.',
    });
    return;
  }

  if (preview === 'dictation-overlay') {
    useVoiceStore.setState({
      state: 'listening',
      mode: 'toggle',
      sessionType: 'dictation',
      audioLevel: 0.62,
      lastTranscript: 'Send the updated release notes to the engineering channel after the Windows build passes.',
      error: null,
    });
    return;
  }

  if (preview === 'setup' || preview.startsWith('setup-')) {
    const stepNum = preview.startsWith('setup-') ? Number(preview.slice(6)) || 1 : 6;
    useOnboardingStore.setState({
      currentStep: stepNum,
      status: {
        ...useOnboardingStore.getState().status,
        is_completed: false,
      },
    });
    return;
  }

  if (preview === 'history-50') {
    const convs = Array.from({ length: 50 }, (_, i) => ({
      id: `conv-p-${i + 1}`,
      title:
        i % 5 === 0
          ? `Long architectural review thread #${i + 1}: unifying SQLite persistence, Tauri IPC contracts, and multi-monitor DPI scaling`
          : `Assistant task #${i + 1} — check system status and summarize logs`,
      preview: `Preview message snippet ${i + 1} with realistic text length for layout truncation checking.`,
      pinned: i < 2,
      archived: i >= 47,
      message_count: (i % 9) + 2,
      created_at_ms: now - i * 3600_000,
      updated_at_ms: now - i * 1800_000,
    }));
    const seed = () => useConversationStore.setState({ conversations: convs, loading: false, error: null });
    seed();
    window.setTimeout(seed, 350);
    window.setTimeout(seed, 900);
  }
}
