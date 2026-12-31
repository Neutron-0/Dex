// Chat Screen
// Readable column, composer pinned at bottom even when empty.
// No greeting hero, no suggestion card grid, no sparkle/robot icons, no companion pet.
// Tool steps collapse to one line; inline approvals show exact action and target.

import React, { useEffect, useRef, useState } from 'react';
import { Check, Copy, RotateCcw, Volume2, VolumeX } from 'lucide-react';
import { useChatStore } from '../../stores/chatStore';
import { useConversationStore } from '../../stores/conversationStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { MarkdownRenderer } from '../../components/MarkdownRenderer';
import { MessageComposer } from './MessageComposer';
import { TaskDetailsDrawer, getExecutionProgressText } from './TaskDetailsDrawer';
import { Button } from '../../components/ui';
import { resolveErrorFix } from '../../components/ActivityLine';
import { ttsService } from '../../services/ttsService';
import { webSpeechService } from '../../services/webSpeechService';
import { isTauri } from '../../services/tauriBridge';

export const ChatView: React.FC = () => {
  const messages = useChatStore((s) => s.messages);
  const inputValue = useChatStore((s) => s.inputValue);
  const setInputValue = useChatStore((s) => s.setInputValue);
  const addMessage = useChatStore((s) => s.addMessage);
  const ensureActiveConversation = useConversationStore((s) => s.ensureActiveConversation);

  const startExecution = useExecutionStore((s) => s.startExecution);
  const isExecuting = useExecutionStore((s) => s.isExecuting);
  const execStatus = useExecutionStore((s) => s.status);
  const currentExecution = useExecutionStore((s) => s.currentExecution);
  const approveStep = useExecutionStore((s) => s.approveStep);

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

  useEffect(() => {
    const unsub = ttsService.onSpeakingChange((speaking) => {
      if (!speaking) setActiveSpeakingId(null);
    });
    return () => unsub();
  }, []);

  const isDictationActive = voiceState === 'listening' && sessionType === 'dictation';
  const isAssistantActive = voiceState === 'listening' && sessionType === 'assistant';
  const waitingStep = currentExecution?.steps?.find((s) => s.status === 'waiting_approval');

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'auto' });
  }, [messages.length]);

  const sendPrompt = async (rawPrompt: string) => {
    const prompt = rawPrompt.trim();
    if (!prompt || isExecuting) return;

    try {
      await ensureActiveConversation(prompt);
    } catch {
      // Proceed even if conversation metadata creation fails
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
        content: `Could not start task: ${err instanceof Error ? err.message : String(err)}`,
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
        window.setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1500);
      });
    }
  };

  const findPrecedingPrompt = (index: number): string | null => {
    for (let i = index - 1; i >= 0; i--) {
      if (messages[i].role === 'user') {
        return messages[i].content.replace(/^\[Preview\]\s*/, '');
      }
    }
    return null;
  };

  return (
    <div className="flex flex-col h-full bg-[var(--bg-app)] text-[var(--text-primary)]">
      {/* Scrollable transcript column */}
      <div className="flex-1 overflow-y-auto px-4 py-4">
        <div className="max-w-3xl mx-auto h-full">
          {messages.length === 0 ? (
            <div className="h-full flex items-end pb-3 px-3">
              <p className="text-[12px] text-[var(--text-muted)]">
                Type a task below, press <span className="font-mono">Ctrl+K</span> for actions,{' '}
                <span className="font-mono">F8</span> to dictate, or{' '}
                <span className="font-mono">F9</span> to talk.
              </p>
            </div>
          ) : (
            <div className="space-y-4">
              {messages.map((msg, index) => {
                if (msg.role === 'system') {
                  const looksLikeError = /could not|failed|error|unreachable|offline|stopped/i.test(msg.content);
                  const fix = looksLikeError ? resolveErrorFix(msg.content) : null;
                  return (
                    <div
                      key={msg.id}
                      className={`flex flex-wrap items-center justify-between gap-2 text-[12px] border-l-2 pl-2.5 py-1 ${
                        looksLikeError
                          ? 'border-[var(--state-error)] text-[var(--text-primary)]'
                          : 'border-[var(--border-strong)] text-[var(--text-muted)]'
                      }`}
                    >
                      <span className="min-w-0 flex-1">{msg.content}</span>
                      {fix && (
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() =>
                            window.dispatchEvent(
                              new CustomEvent('dex:navigate-tab', { detail: fix.tab })
                            )
                          }
                        >
                          {fix.label}
                        </Button>
                      )}
                    </div>
                  );
                }

                if (msg.role === 'user') {
                  return (
                    <div key={msg.id} className="flex justify-end">
                      <div className="max-w-[82%] rounded-[8px] px-3 py-2 bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[var(--text-primary)]">
                        <div className="text-[14px] leading-relaxed whitespace-pre-wrap break-words">
                          {msg.content}
                        </div>
                        <div className="text-[12px] text-[var(--text-muted)] mt-1 text-right">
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
                  <article key={msg.id} className="group space-y-1.5 border-b border-[var(--border-subtle)] pb-3">
                    <div className="flex items-center gap-2 text-[12px] text-[var(--text-muted)]">
                      <span className="font-semibold text-[var(--text-primary)]">Dex</span>
                      <span>
                        {new Date(msg.timestamp).toLocaleTimeString([], {
                          hour: '2-digit',
                          minute: '2-digit',
                        })}
                      </span>
                    </div>

                    {msg.steps &&
                      (msg.steps.length > 0 ||
                        msg.status === 'running' ||
                        msg.status === 'waiting_approval' ||
                        msg.status === 'paused') && (
                        <TaskDetailsDrawer status={msg.status} steps={msg.steps} />
                      )}

                    {msg.content ? (
                      <MarkdownRenderer content={msg.content} />
                    ) : msg.status === 'running' ? (
                      <p className="text-[14px] text-[var(--text-secondary)]">
                        {getExecutionProgressText(msg.status, msg.steps)}
                      </p>
                    ) : null}

                    {msg.content && (
                      <div className="flex items-center gap-1 pt-0.5">
                        <button
                          type="button"
                          onClick={() => handleCopy(msg.id, msg.content)}
                          aria-label={copiedId === msg.id ? 'Copied' : 'Copy'}
                          className="inline-flex items-center gap-1 px-2 py-1 rounded-[4px] text-[12px] text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
                        >
                          {copiedId === msg.id ? (
                            <Check className="w-3.5 h-3.5 text-[var(--state-ok)]" />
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
                          aria-label={activeSpeakingId === msg.id ? 'Stop speaking' : 'Speak'}
                          className="inline-flex items-center gap-1 px-2 py-1 rounded-[4px] text-[12px] text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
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
                            aria-label="Retry"
                            className="inline-flex items-center gap-1 px-2 py-1 rounded-[4px] text-[12px] text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] cursor-pointer"
                          >
                            <RotateCcw className="w-3.5 h-3.5" />
                            <span>Retry</span>
                          </button>
                        )}
                      </div>
                    )}
                  </article>
                );
              })}

              {/* Inline approval row showing exact action and target */}
              {execStatus === 'waiting_approval' && waitingStep && currentExecution && (
                <div
                  role="region"
                  aria-label="Approval required"
                  className="flex flex-wrap items-center justify-between gap-3 px-3 py-2.5 rounded-[4px] bg-[var(--warning-soft)] border border-[var(--warning-border)]"
                >
                  <div className="min-w-0 flex-1">
                    <div className="text-[12px] font-semibold text-[var(--warning)]">
                      Approval required
                    </div>
                    <div className="text-[14px] text-[var(--text-primary)] mt-0.5 break-words">
                      <span className="font-mono text-[12px]">{waitingStep.tool_name}</span>
                      {waitingStep.intent ? ` — ${waitingStep.intent}` : ''}
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => void approveStep(currentExecution.id, waitingStep.id, false)}
                    >
                      Deny
                    </Button>
                    <Button
                      size="sm"
                      variant="primary"
                      onClick={() => void approveStep(currentExecution.id, waitingStep.id, true)}
                    >
                      Allow
                    </Button>
                  </div>
                </div>
              )}

              <div ref={messagesEndRef} />
            </div>
          )}
        </div>
      </div>

      {/* Composer pinned at bottom even when empty */}
      <div className="px-4 pb-3 pt-2 border-t border-[var(--border-subtle)] bg-[var(--bg-surface)] shrink-0">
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
            autoFocus
          />
        </div>
      </div>
    </div>
  );
};
