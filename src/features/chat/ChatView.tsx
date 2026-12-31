// Assistant Home & Conversation Experience

import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  Activity,
  CalendarClock,
  Check,
  Copy,
  Eye,
  FolderSearch,
  Pause,
  Play,
  RotateCcw,
  Sparkles,
  Square,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { useChatStore } from '../../stores/chatStore';
import { useConversationStore } from '../../stores/conversationStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { ProactiveSuggestionsFeed } from '../proactive/ProactiveSuggestionsFeed';
import { PetCanvas } from '../pet/PetCanvas';
import { MarkdownRenderer } from '../../components/MarkdownRenderer';
import { MessageComposer } from './MessageComposer';
import { TaskDetailsDrawer, getExecutionProgressText } from './TaskDetailsDrawer';
import { ttsService } from '../../services/ttsService';
import { webSpeechService } from '../../services/webSpeechService';
import { isTauri } from '../../services/tauriBridge';

function getTimeGreeting(): string {
  const hour = new Date().getHours();
  if (hour < 12) return 'Good morning.';
  if (hour < 17) return 'Good afternoon.';
  return 'Good evening.';
}

const SUGGESTIONS = [
  {
    icon: <Activity className="w-4 h-4 text-[var(--accent)]" />,
    title: 'Help me with my computer',
    subtitle: 'Check system health and open windows',
    prompt: 'Check my system health, CPU usage, and open windows',
  },
  {
    icon: <Eye className="w-4 h-4 text-[var(--info)]" />,
    title: "Explain what's on my screen",
    subtitle: 'Take a screenshot and summarize what is open',
    prompt: 'Take a screenshot of my desktop and explain what is currently on my screen',
  },
  {
    icon: <FolderSearch className="w-4 h-4 text-[var(--success)]" />,
    title: 'Find something on my PC',
    subtitle: 'Search your files and recent documents',
    prompt: 'Find recently modified files in my Documents folder',
  },
  {
    icon: <CalendarClock className="w-4 h-4 text-[var(--warning)]" />,
    title: 'Manage my routines',
    subtitle: 'Review active routines and scheduled tasks',
    prompt: 'List my active routines and scheduled tasks',
  },
];

export const ChatView: React.FC = () => {
  const messages = useChatStore((s) => s.messages);
  const inputValue = useChatStore((s) => s.inputValue);
  const setInputValue = useChatStore((s) => s.setInputValue);
  const addMessage = useChatStore((s) => s.addMessage);
  const approvalDialog = useChatStore((s) => s.approvalDialog);
  const ensureActiveConversation = useConversationStore((s) => s.ensureActiveConversation);

  const startExecution = useExecutionStore((s) => s.startExecution);
  const isExecuting = useExecutionStore((s) => s.isExecuting);
  const execStatus = useExecutionStore((s) => s.status);
  const pauseExecution = useExecutionStore((s) => s.pauseExecution);
  const resumeExecution = useExecutionStore((s) => s.resumeExecution);
  const cancelExecution = useExecutionStore((s) => s.cancelExecution);

  const voiceState = useVoiceStore((s) => s.state);
  const sessionType = useVoiceStore((s) => s.sessionType);
  const startDictation = useVoiceStore((s) => s.startDictation);
  const startAssistant = useVoiceStore((s) => s.startAssistant);
  const stopDictation = useVoiceStore((s) => s.stopDictation);

  const [activeSpeakingId, setActiveSpeakingId] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [dryRun, setDryRun] = useState(false);
  const [isWebSpeechActive, setIsWebSpeechActive] = useState(false);
  const messagesEndRef = useRef<HTMLDivElement | null>(null);

  const greeting = useMemo(() => getTimeGreeting(), []);

  useEffect(() => {
    const unsub = ttsService.onSpeakingChange((speaking) => {
      if (!speaking) setActiveSpeakingId(null);
    });
    return () => unsub();
  }, []);

  const isDictationActive = voiceState === 'listening' && sessionType === 'dictation';
  const isAssistantActive = voiceState === 'listening' && sessionType === 'assistant';

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages.length]);

  const sendPrompt = async (rawPrompt: string) => {
    const prompt = rawPrompt.trim();
    if (!prompt || isExecuting) return;

    try {
      await ensureActiveConversation(prompt);
    } catch {
      // Proceed even if conversation metadata creation fails; execution still runs
    }

    addMessage({
      role: 'user',
      content: dryRun ? `[Preview] ${prompt}` : prompt,
    });
    setInputValue('');

    try {
      await startExecution(prompt, dryRun);
    } catch (err: unknown) {
      addMessage({
        role: 'system',
        content: `Failed to start task: ${err instanceof Error ? err.message : String(err)}`,
      });
    }
  };

  useEffect(() => {
    if (isTauri()) return;
    const unsubSpeech = webSpeechService.onTranscript((transcript, isFinal) => {
      setInputValue(transcript);
      if (isFinal) {
        const prompt = transcript.trim();
        if (prompt && !isExecuting) {
          void sendPrompt(prompt);
          webSpeechService.stopListening();
          setIsWebSpeechActive(false);
        }
      }
    });
    const unsubStatus = webSpeechService.onStatus((active) => setIsWebSpeechActive(active));
    return () => {
      unsubSpeech();
      unsubStatus();
    };
  }, [isExecuting, setInputValue]);

  const handleDictationToggle = () => {
    if (isDictationActive || isWebSpeechActive) {
      void stopDictation();
      if (!isTauri()) webSpeechService.stopListening();
    } else {
      void startDictation('toggle');
      if (!isTauri() && webSpeechService.isSupported()) {
        webSpeechService.startListening();
      }
    }
  };

  const handleAssistantToggle = () => {
    if (isAssistantActive || isWebSpeechActive) {
      void stopDictation();
      if (!isTauri()) webSpeechService.stopListening();
    } else {
      void startAssistant('toggle');
      if (!isTauri() && webSpeechService.isSupported()) {
        webSpeechService.startListening();
      }
    }
  };

  const handleCopy = (id: string, text: string) => {
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
      void navigator.clipboard.writeText(text).then(() => {
        setCopiedId(id);
        window.setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1600);
      });
    }
  };

  // Find the preceding user prompt for an assistant message so Retry works cleanly
  const findPrecedingPrompt = (index: number): string | null => {
    for (let i = index - 1; i >= 0; i--) {
      if (messages[i].role === 'user') {
        return messages[i].content.replace(/^\[Preview\]\s*/, '');
      }
    }
    return null;
  };

  const isHome = messages.length === 0;

  return (
    <div className="flex flex-col h-full bg-[var(--bg-app)] text-[var(--text-primary)]">
      {isHome ? (
        /* Assistant Home Screen */
        <div className="flex-1 overflow-y-auto flex flex-col items-center justify-center px-6 py-8">
          <div className="w-full max-w-2xl space-y-6">
            <ProactiveSuggestionsFeed />

            {/* Live summary: what Dex is doing, what needs approval, and what you can say */}
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5 text-xs">
              <div className="p-3 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-1">
                <div className="text-[10px] uppercase tracking-wider font-semibold text-[var(--text-muted)]">
                  Dex is doing
                </div>
                <div className="font-medium text-[var(--text-primary)]">
                  {isExecuting
                    ? getExecutionProgressText(
                        execStatus === 'waiting_approval' ||
                          execStatus === 'paused' ||
                          execStatus === 'failed' ||
                          execStatus === 'cancelled' ||
                          execStatus === 'completed'
                          ? execStatus
                          : 'running'
                      )
                    : isAssistantActive
                      ? 'Listening to you'
                      : isDictationActive
                        ? 'Dictating into active app'
                        : 'Ready & standing by'}
                </div>
              </div>
              <div className="p-3 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-1">
                <div className="text-[10px] uppercase tracking-wider font-semibold text-[var(--text-muted)]">
                  Needs approval
                </div>
                <div className={`font-medium ${approvalDialog?.isOpen ? 'text-[var(--warning)]' : 'text-[var(--text-primary)]'}`}>
                  {approvalDialog?.isOpen
                    ? `${approvalDialog.toolName} waiting`
                    : 'Nothing waiting'}
                </div>
              </div>
              <div className="p-3 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-1">
                <div className="text-[10px] uppercase tracking-wider font-semibold text-[var(--text-muted)]">
                  What you can say
                </div>
                <div className="text-[var(--text-secondary)]">
                  “Hey Dex”, “Stop”, <span className="font-mono">F8</span> dictate, <span className="font-mono">F9</span> talk
                </div>
              </div>
            </div>

            <div className="flex flex-col items-center text-center space-y-3">
              <div className="w-16 h-16 rounded-full bg-[var(--bg-surface)] border border-[var(--border-subtle)] flex items-center justify-center shadow-[var(--shadow-sm)] overflow-hidden">
                <span className="scale-150 flex items-center justify-center">
                  <PetCanvas size={56} mini />
                </span>
              </div>
              <div className="space-y-1">
                <h2 className="text-2xl sm:text-3xl font-semibold tracking-tight text-[var(--text-primary)]">
                  {greeting}
                </h2>
                <p className="text-base text-[var(--text-secondary)]">
                  What can I help you with?
                </p>
              </div>
            </div>

            <MessageComposer
              value={inputValue}
              onChange={setInputValue}
              onSubmit={() => void sendPrompt(inputValue)}
              isExecuting={isExecuting}
              isAssistantListening={isAssistantActive || isWebSpeechActive}
              isDictationListening={isDictationActive}
              onToggleAssistantVoice={handleAssistantToggle}
              onToggleDictation={handleDictationToggle}
              dryRun={dryRun}
              onToggleDryRun={() => setDryRun((v) => !v)}
              autoFocus
            />

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              {SUGGESTIONS.map((item) => (
                <button
                  key={item.title}
                  type="button"
                  onClick={() => setInputValue(item.prompt)}
                  className="flex items-start gap-3 p-3.5 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] hover:bg-[var(--bg-elevated)] border border-[var(--border-subtle)] hover:border-[var(--border-strong)] text-left transition-colors cursor-pointer group"
                >
                  <span className="mt-0.5 p-1.5 rounded-[var(--radius-md)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] shrink-0">
                    {item.icon}
                  </span>
                  <div className="min-w-0">
                    <div className="text-[13px] font-medium text-[var(--text-primary)] group-hover:text-[var(--accent)] transition-colors">
                      {item.title}
                    </div>
                    <div className="text-xs text-[var(--text-muted)] mt-0.5">
                      {item.subtitle}
                    </div>
                  </div>
                </button>
              ))}
            </div>
          </div>
        </div>
      ) : (
        /* Active Conversation Transcript */
        <>
          <div className="flex-1 overflow-y-auto px-4 sm:px-6 py-6">
            <div className="max-w-3xl mx-auto space-y-6">
              {messages.map((msg, index) => {
                if (msg.role === 'system') {
                  return (
                    <div
                      key={msg.id}
                      className="flex justify-center"
                    >
                      <span className="px-3 py-1 rounded-full bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs text-[var(--text-muted)]">
                        {msg.content}
                      </span>
                    </div>
                  );
                }

                if (msg.role === 'user') {
                  return (
                    <div key={msg.id} className="flex justify-end">
                      <div className="max-w-[80%] rounded-[var(--radius-xl)] rounded-br-[var(--radius-sm)] px-4 py-3 bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--text-primary)]">
                        <div className="text-[15px] leading-[1.6] whitespace-pre-wrap break-words">
                          {msg.content}
                        </div>
                        <div className="text-[11px] text-[var(--text-muted)] mt-1 text-right">
                          {new Date(msg.timestamp).toLocaleTimeString([], {
                            hour: '2-digit',
                            minute: '2-digit',
                          })}
                        </div>
                      </div>
                    </div>
                  );
                }

                const retryPrompt = findPrecedingPrompt(index);

                return (
                  <article key={msg.id} className="group flex items-start gap-3">
                    <div className="w-7 h-7 rounded-full bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex items-center justify-center text-[var(--accent)] shrink-0 mt-0.5">
                      <Sparkles className="w-3.5 h-3.5" />
                    </div>
                    <div className="flex-1 min-w-0 space-y-1.5">
                      <div className="flex items-center gap-2 text-xs text-[var(--text-muted)]">
                        <span className="font-semibold text-[var(--text-primary)]">Dex</span>
                        <span>
                          {new Date(msg.timestamp).toLocaleTimeString([], {
                            hour: '2-digit',
                            minute: '2-digit',
                          })}
                        </span>
                      </div>

                      {msg.steps && (msg.steps.length > 0 || msg.status === 'running' || msg.status === 'waiting_approval' || msg.status === 'paused') && (
                        <TaskDetailsDrawer status={msg.status} steps={msg.steps} />
                      )}

                      {msg.content ? (
                        <MarkdownRenderer content={msg.content} />
                      ) : msg.status === 'running' ? (
                        <p className="text-[15px] text-[var(--text-secondary)]">
                          {getExecutionProgressText(msg.status, msg.steps)}
                        </p>
                      ) : null}

                      {/* Unobtrusive Message Actions */}
                      {msg.content && (
                        <div className="flex items-center gap-1 pt-1 opacity-70 group-hover:opacity-100 focus-within:opacity-100 transition-opacity">
                          <button
                            type="button"
                            onClick={() => handleCopy(msg.id, msg.content)}
                            aria-label={copiedId === msg.id ? 'Copied response' : 'Copy response'}
                            title="Copy response"
                            className="inline-flex items-center gap-1 px-2 py-1 rounded-[var(--radius-sm)] text-xs text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
                          >
                            {copiedId === msg.id ? (
                              <Check className="w-3.5 h-3.5 text-[var(--success)]" />
                            ) : (
                              <Copy className="w-3.5 h-3.5" />
                            )}
                            <span>{copiedId === msg.id ? 'Copied' : 'Copy'}</span>
                          </button>

                          <button
                            type="button"
                            onClick={() => {
                              if (activeSpeakingId === msg.id) {
                                ttsService.stop();
                                setActiveSpeakingId(null);
                              } else {
                                setActiveSpeakingId(msg.id);
                                void ttsService
                                  .speak(msg.content)
                                  .catch(() => {})
                                  .finally(() => {
                                    setActiveSpeakingId((cur) => (cur === msg.id ? null : cur));
                                  });
                              }
                            }}
                            aria-label={activeSpeakingId === msg.id ? 'Stop speaking' : 'Speak response'}
                            title={activeSpeakingId === msg.id ? 'Stop speaking' : 'Speak response'}
                            className="inline-flex items-center gap-1 px-2 py-1 rounded-[var(--radius-sm)] text-xs text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
                          >
                            {activeSpeakingId === msg.id ? (
                              <VolumeX className="w-3.5 h-3.5 text-[var(--accent)]" />
                            ) : (
                              <Volume2 className="w-3.5 h-3.5" />
                            )}
                            <span>{activeSpeakingId === msg.id ? 'Stop' : 'Speak'}</span>
                          </button>

                          {retryPrompt && !isExecuting && (
                            <button
                              type="button"
                              onClick={() => void sendPrompt(retryPrompt)}
                              aria-label="Retry request"
                              title="Retry request"
                              className="inline-flex items-center gap-1 px-2 py-1 rounded-[var(--radius-sm)] text-xs text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
                            >
                              <RotateCcw className="w-3.5 h-3.5" />
                              <span>Retry</span>
                            </button>
                          )}
                        </div>
                      )}
                    </div>
                  </article>
                );
              })}

              {isExecuting && (
                <div className="flex items-center justify-between gap-3 px-4 py-2.5 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs">
                  <span className="flex items-center gap-2 text-[var(--text-secondary)]">
                    <span className="w-2 h-2 rounded-full bg-[var(--accent)] animate-pulse" />
                    <span>{getExecutionProgressText(execStatus === 'waiting_approval' ? 'waiting_approval' : execStatus === 'paused' ? 'paused' : 'running')}</span>
                  </span>
                  <span className="flex items-center gap-1.5">
                    {execStatus === 'paused' ? (
                      <button
                        type="button"
                        onClick={() => void resumeExecution()}
                        className="inline-flex items-center gap-1 px-2.5 py-1 rounded-[var(--radius-sm)] bg-[var(--success-soft)] text-[var(--success)] font-medium cursor-pointer"
                      >
                        <Play className="w-3 h-3" /> Resume
                      </button>
                    ) : (
                      <button
                        type="button"
                        onClick={() => void pauseExecution()}
                        className="inline-flex items-center gap-1 px-2.5 py-1 rounded-[var(--radius-sm)] bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] font-medium cursor-pointer"
                      >
                        <Pause className="w-3 h-3" /> Pause
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => void cancelExecution()}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-[var(--radius-sm)] bg-[var(--error-soft)] text-[var(--error)] font-medium cursor-pointer"
                    >
                      <Square className="w-3 h-3" /> Stop
                    </button>
                  </span>
                </div>
              )}

              <div ref={messagesEndRef} />
            </div>
          </div>

          {/* Bottom Anchored Composer */}
          <div className="px-4 sm:px-6 pb-4 pt-2 bg-[var(--bg-app)]">
            <div className="max-w-3xl mx-auto">
              <MessageComposer
                value={inputValue}
                onChange={setInputValue}
                onSubmit={() => void sendPrompt(inputValue)}
                isExecuting={isExecuting}
                isAssistantListening={isAssistantActive || isWebSpeechActive}
                isDictationListening={isDictationActive}
                onToggleAssistantVoice={handleAssistantToggle}
                onToggleDictation={handleDictationToggle}
                dryRun={dryRun}
                onToggleDryRun={() => setDryRun((v) => !v)}
              />
            </div>
          </div>
        </>
      )}
    </div>
  );
};
