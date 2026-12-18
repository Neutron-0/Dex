// Main Chat View Component

import React, { useRef, useEffect, useState } from 'react';
import { useChatStore } from '../../stores/chatStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { StepCard } from './StepCard';
import { ProactiveSuggestionsFeed } from '../proactive/ProactiveSuggestionsFeed';
import { ttsService } from '../../services/ttsService';
import { webSpeechService } from '../../services/webSpeechService';
import { isTauri } from '../../services/tauriBridge';
import {
  Send,
  Sparkles,
  Terminal,
  HardDrive,
  Eye,
  Activity,
  Mic,
  MicOff,
  Bot,
  Volume2,
  VolumeX,
  Globe,
  Hash,
  Pause,
  Play,
  Square,
} from 'lucide-react';

export const ChatView: React.FC = () => {
  const messages = useChatStore((s) => s.messages);
  const inputValue = useChatStore((s) => s.inputValue);
  const setInputValue = useChatStore((s) => s.setInputValue);
  const addMessage = useChatStore((s) => s.addMessage);
  const startExecution = useExecutionStore((s) => s.startExecution);
  const isExecuting = useExecutionStore((s) => s.isExecuting);
  const execStatus = useExecutionStore((s) => s.status);
  const pauseExecution = useExecutionStore((s) => s.pauseExecution);
  const resumeExecution = useExecutionStore((s) => s.resumeExecution);
  const cancelExecution = useExecutionStore((s) => s.cancelExecution);
  const [activeSpeakingId, setActiveSpeakingId] = useState<string | null>(null);
  const [dryRun, setDryRun] = useState(false);
  const voiceState = useVoiceStore((s) => s.state);
  const sessionType = useVoiceStore((s) => s.sessionType);
  const startDictation = useVoiceStore((s) => s.startDictation);
  const startAssistant = useVoiceStore((s) => s.startAssistant);
  const stopDictation = useVoiceStore((s) => s.stopDictation);
  const messagesEndRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const unsub = ttsService.onSpeakingChange((speaking) => {
      if (!speaking) {
        setActiveSpeakingId(null);
      }
    });
    return () => unsub();
  }, []);

  const isDictationActive = voiceState === 'listening' && sessionType === 'dictation';
  const isAssistantActive = voiceState === 'listening' && sessionType === 'assistant';

  const scrollToBottom = () => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  };

  useEffect(() => {
    scrollToBottom();
  }, [messages]);

  const handleSubmit = async (e?: React.FormEvent) => {
    if (e) e.preventDefault();
    const prompt = inputValue.trim();
    if (!prompt || isExecuting) return;

    // 1. Add user message to chat transcript
    addMessage({
      role: 'user',
      content: dryRun ? `[Dry run] ${prompt}` : prompt,
    });
    setInputValue('');

    // 2. Trigger Authoritative Rust Execution Engine
    try {
      await startExecution(prompt, dryRun);
    } catch (err: any) {
      addMessage({
        role: 'system',
        content: `Failed to start execution: ${err?.message || err}`,
      });
    }
  };

  const handleQuickPrompt = (prompt: string) => {
    setInputValue(prompt);
  };

  const [isWebSpeechActive, setIsWebSpeechActive] = useState(false);

  useEffect(() => {
    if (isTauri()) return;

    const unsubSpeech = webSpeechService.onTranscript((transcript, isFinal) => {
      setInputValue(transcript);
      if (isFinal) {
        const prompt = transcript.trim();
        if (prompt && !isExecuting) {
          addMessage({
            role: 'user',
            content: prompt,
          });
          setInputValue('');
          // Backend can still refuse (single-actuator guard race); surface
          // it instead of an unhandled rejection.
          void startExecution(prompt).catch((err: unknown) => {
            addMessage({
              role: 'system',
              content: `Failed to start execution: ${String(err)}`,
            });
          });
          webSpeechService.stopListening();
          setIsWebSpeechActive(false);
        }
      }
    });

    const unsubStatus = webSpeechService.onStatus((active) => {
      setIsWebSpeechActive(active);
    });

    return () => {
      unsubSpeech();
      unsubStatus();
    };
  }, [addMessage, isExecuting, setInputValue, startExecution]);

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

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200">
      {/* Proactive Suggestions Feed */}
      <ProactiveSuggestionsFeed />

      {/* Transcript List */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4">
        {messages.map((msg) => (
          <div
            key={msg.id}
            className={`flex flex-col ${
              msg.role === 'user' ? 'items-end' : 'items-start'
            }`}
          >
            <div
              className={`max-w-[85%] rounded-2xl p-4 text-xs leading-relaxed shadow-md ${
                msg.role === 'user'
                  ? 'bg-violet-600 text-white rounded-br-none'
                  : 'bg-[#151622] border border-[#24263a] text-gray-200 rounded-bl-none'
              }`}
            >
              {/* Message Header */}
              <div className="flex items-center justify-between gap-1.5 text-[10px] text-gray-400 mb-1 font-medium">
                <div className="flex items-center gap-1.5">
                  <span>{msg.role === 'user' ? 'You' : 'Dex'}</span>
                </div>
                {msg.role === 'assistant' && (
                  <button
                    type="button"
                    onClick={() => {
                      if (activeSpeakingId === msg.id) {
                        ttsService.stop();
                        setActiveSpeakingId(null);
                      } else {
                        setActiveSpeakingId(msg.id);
                        // Always clear the indicator when speech ends (or
                        // never starts, e.g. status-narration filter):
                        // previously it stuck on the "stop" icon forever.
                        void ttsService
                          .speak(msg.content)
                          .catch(() => {})
                          .finally(() => {
                            setActiveSpeakingId((cur) => (cur === msg.id ? null : cur));
                          });
                      }
                    }}
                    className="p-1 rounded hover:bg-[#23263b] text-gray-400 hover:text-cyan-300 transition-colors"
                    title="Listen with Human Neural Voice"
                    aria-label="Listen with Human Neural Voice"
                  >
                    {activeSpeakingId === msg.id ? (
                      <VolumeX className="w-3.5 h-3.5 text-cyan-400" />
                    ) : (
                      <Volume2 className="w-3.5 h-3.5" />
                    )}
                  </button>
                )}
              </div>

              {/* Execution Steps Accordion (if multi-step agent run) */}
              {msg.steps && msg.steps.length > 0 && (
                <div className="my-2 space-y-1">
                  <div className="text-[11px] font-semibold text-violet-300 flex items-center gap-1 mb-1">
                    <Sparkles className="w-3 h-3" />
                    Autonomous Plan ({msg.steps.length} steps)
                  </div>
                  {msg.steps.map((s) => (
                    <StepCard
                      key={s.stepNumber}
                      stepNumber={s.stepNumber}
                      intent={s.intent}
                      toolName={s.toolName}
                      status={s.status}
                      observation={s.observation}
                    />
                  ))}
                </div>
              )}

              {/* Message Text */}
              <div className="whitespace-pre-wrap">{msg.content}</div>

              {/* Timestamp */}
              <div className="text-[9px] text-gray-400/70 mt-1 text-right">
                {new Date(msg.timestamp).toLocaleTimeString([], {
                  hour: '2-digit',
                  minute: '2-digit',
                })}
              </div>
            </div>
          </div>
        ))}

        {isExecuting && (
          <div className="flex items-center gap-2 text-xs text-violet-400 p-2 font-mono">
            <span className="w-2 h-2 rounded-full bg-violet-400 animate-ping" />
            <span>
              {execStatus === 'paused'
                ? 'Execution paused'
                : execStatus === 'waiting_approval'
                  ? 'Waiting for approval…'
                  : 'Dex execution engine is synthesizing steps...'}
            </span>
            <span className="ml-auto flex items-center gap-1.5">
              {execStatus === 'paused' ? (
                <button
                  type="button"
                  onClick={() => void resumeExecution()}
                  className="flex items-center gap-1 px-2 py-1 rounded-md bg-[#1c1d2e] hover:bg-[#24263a] text-[11px] text-gray-300"
                  title="Resume execution"
                aria-label="Resume execution"
                >
                  <Play className="w-3 h-3" /> Resume
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => void pauseExecution()}
                  className="flex items-center gap-1 px-2 py-1 rounded-md bg-[#1c1d2e] hover:bg-[#24263a] text-[11px] text-gray-300"
                  title="Pause execution"
                aria-label="Pause execution"
                >
                  <Pause className="w-3 h-3" /> Pause
                </button>
              )}
              <button
                type="button"
                onClick={() => void cancelExecution()}
                className="flex items-center gap-1 px-2 py-1 rounded-md bg-[#1c1d2e] hover:bg-[#3a2028] text-[11px] text-rose-300"
                title="Cancel execution"
                aria-label="Cancel execution"
              >
                <Square className="w-3 h-3" /> Stop
              </button>
            </span>
          </div>
        )}

        <div ref={messagesEndRef} />
      </div>

      {/* Suggested Quick Capabilities / Prompts */}
      {messages.length <= 1 && (
        <div className="px-4 py-2 border-t border-[#1e2030] bg-[#11121c] flex items-center gap-2 overflow-x-auto select-none shrink-0">
          <button
            onClick={() => handleQuickPrompt('Deep research latest quantum computing breakthroughs')}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#181928] hover:bg-[#23263b] text-gray-300 text-[11px] font-medium border border-[#2b2d42] transition-colors shrink-0"
          >
            <Globe className="w-3 h-3 text-cyan-400" />
            <span>Autonomous Web Research</span>
          </button>

          <button
            onClick={() => handleQuickPrompt('Show interactive Set-of-Marks numbers')}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#181928] hover:bg-[#23263b] text-gray-300 text-[11px] font-medium border border-[#2b2d42] transition-colors shrink-0"
          >
            <Hash className="w-3 h-3 text-pink-400" />
            <span>Show Numbers (Voice Access)</span>
          </button>

          <button
            onClick={() => handleQuickPrompt('Check CPU temperature and system health')}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#181928] hover:bg-[#23263b] text-gray-300 text-[11px] font-medium border border-[#2b2d42] transition-colors shrink-0"
          >
            <Activity className="w-3 h-3 text-emerald-400" />
            <span>System Stats & CPU Temp</span>
          </button>

          <button
            onClick={() => handleQuickPrompt('Take a screenshot of the desktop')}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-[#181928] hover:bg-[#23263b] text-gray-300 text-[11px] font-medium border border-[#2b2d42] transition-colors shrink-0"
          >
            <Eye className="w-3 h-3 text-violet-400" />
            <span>Screenshot</span>
          </button>
        </div>
      )}

      {/* Input Form */}
      <div className="p-3 border-t border-[#1e2030] bg-[#11121c]">
        <form onSubmit={handleSubmit} className="flex items-center gap-2">
          <input
            type="text"
            maxLength={8000}
            value={inputValue}
            onChange={(e) => setInputValue(e.target.value)}
            placeholder={
              isExecuting
                ? 'Dex is executing plan...'
                : isAssistantActive || isWebSpeechActive
                ? 'Voice Assistant listening (Speak now)...'
                : isDictationActive
                ? 'Dictation active (F8)...'
                : 'Ask Dex to analyze, plan, or control Windows (F9 or click mic)...'
            }
            disabled={isExecuting}
            className="flex-1 px-4 py-2.5 rounded-xl bg-[#181928] border border-[#2c2f48] focus:border-violet-500 focus:outline-none text-xs text-gray-100 placeholder-gray-500 transition-colors disabled:opacity-50"
          />

          {/* Voice Assistant Toggle Button (F9) */}
          <button
            type="button"
            onClick={handleAssistantToggle}
            className={`p-2.5 rounded-xl border transition-all flex items-center justify-center shrink-0 ${
              isAssistantActive || isWebSpeechActive
                ? 'bg-violet-600 text-white border-violet-400 shadow-lg shadow-violet-600/40 animate-pulse'
                : 'bg-[#181928] hover:bg-[#23263b] text-gray-400 hover:text-violet-300 border-[#2c2f48]'
            }`}
            title={isAssistantActive || isWebSpeechActive ? 'Stop voice assistant' : 'Start Voice Assistant (F9 / Web Speech)'}
              aria-label={isAssistantActive || isWebSpeechActive ? 'Stop voice assistant' : 'Start Voice Assistant'}
          >
            <Bot className="w-4 h-4" />
          </button>

          {/* Universal Dictation Toggle Button (F8) */}
          <button
            type="button"
            onClick={handleDictationToggle}
            className={`p-2.5 rounded-xl border transition-all flex items-center justify-center shrink-0 ${
              isDictationActive
                ? 'bg-cyan-500 text-white border-cyan-400 shadow-lg shadow-cyan-500/30 animate-pulse'
                : 'bg-[#181928] hover:bg-[#23263b] text-gray-400 hover:text-cyan-300 border-[#2c2f48]'
            }`}
            title={isDictationActive ? 'Stop dictation' : 'Start Universal Dictation (F8)'}
              aria-label={isDictationActive ? 'Stop dictation' : 'Start dictation'}
          >
            {isDictationActive ? <MicOff className="w-4 h-4" /> : <Mic className="w-4 h-4" />}
          </button>

          {/* Dry-run toggle: preview the plan (would-be tools/args/targets)
              without actuating anything. */}
          <button
            type="button"
            onClick={() => setDryRun((prev) => !prev)}
            aria-pressed={dryRun}
            title="Dry run: show the plan and would-be actions without executing anything"
              aria-label="Toggle dry run preview"
            className={`px-2.5 py-2.5 rounded-xl border text-[11px] font-semibold transition-all shrink-0 ${
              dryRun
                ? 'bg-amber-600/25 text-amber-300 border-amber-500/50'
                : 'bg-[#181928] hover:bg-[#23263b] text-gray-400 hover:text-amber-300 border-[#2c2f48]'
            }`}
          >
            Dry run
          </button>

          <button
            type="submit"
            disabled={!inputValue.trim() || isExecuting}
            className="p-2.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-white disabled:opacity-40 disabled:hover:bg-violet-600 transition-colors shadow-lg shadow-violet-600/30 flex items-center justify-center shrink-0"
          >
            <Send className="w-4 h-4" />
          </button>
        </form>
      </div>
    </div>
  );
};
