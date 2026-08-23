// Main Chat View Component

import React, { useRef, useEffect } from 'react';
import { useChatStore } from '../../stores/chatStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { StepCard } from './StepCard';
import { ApprovalModal } from './ApprovalModal';
import { Send, Sparkles, Terminal, HardDrive, Eye, Activity, Mic, MicOff, Bot } from 'lucide-react';

export const ChatView: React.FC = () => {
  const { messages, inputValue, setInputValue, addMessage } = useChatStore();
  const { startExecution, isExecuting } = useExecutionStore();
  const {
    state: voiceState,
    sessionType,
    startDictation,
    startAssistant,
    stopDictation,
  } = useVoiceStore();
  const messagesEndRef = useRef<HTMLDivElement | null>(null);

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
      content: prompt,
    });
    setInputValue('');

    // 2. Trigger Authoritative Rust Execution Engine
    try {
      await startExecution(prompt);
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

  const handleDictationToggle = () => {
    if (isDictationActive) {
      void stopDictation();
    } else {
      void startDictation('toggle');
    }
  };

  const handleAssistantToggle = () => {
    if (isAssistantActive) {
      void stopDictation();
    } else {
      void startAssistant('toggle');
    }
  };

  return (
    <div className="flex flex-col h-full bg-[#0e0f17] text-gray-200">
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
              <div className="flex items-center gap-1.5 text-[10px] text-gray-400 mb-1 font-medium">
                {msg.role === 'user' ? 'You' : 'Dex'}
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
              {msg.content && (
                <p className="whitespace-pre-wrap">{msg.content}</p>
              )}
            </div>
          </div>
        ))}
        <div ref={messagesEndRef} />
      </div>

      {/* Quick Prompts */}
      <div className="px-4 py-2 border-t border-[#1e2030] flex items-center gap-2 overflow-x-auto text-[11px]">
        <span className="text-gray-500 shrink-0 font-medium">Try:</span>
        <button
          onClick={() => handleQuickPrompt('What is my system memory and CPU usage?')}
          className="flex items-center gap-1 px-2.5 py-1 rounded-full bg-[#181927] hover:bg-[#222438] text-gray-300 border border-[#282a40] transition-colors shrink-0"
        >
          <Activity className="w-3 h-3 text-violet-400" />
          System Stats
        </button>
        <button
          onClick={() => handleQuickPrompt('List files in current directory')}
          className="flex items-center gap-1 px-2.5 py-1 rounded-full bg-[#181927] hover:bg-[#222438] text-gray-300 border border-[#282a40] transition-colors shrink-0"
        >
          <HardDrive className="w-3 h-3 text-blue-400" />
          List Files
        </button>
        <button
          onClick={() => handleQuickPrompt('Take a screenshot of my screen')}
          className="flex items-center gap-1 px-2.5 py-1 rounded-full bg-[#181927] hover:bg-[#222438] text-gray-300 border border-[#282a40] transition-colors shrink-0"
        >
          <Eye className="w-3 h-3 text-amber-400" />
          Screenshot
        </button>
        <button
          onClick={() => handleQuickPrompt('What windows are currently open?')}
          className="flex items-center gap-1 px-2.5 py-1 rounded-full bg-[#181927] hover:bg-[#222438] text-gray-300 border border-[#282a40] transition-colors shrink-0"
        >
          <Terminal className="w-3 h-3 text-emerald-400" />
          Windows
        </button>
      </div>

      {/* Input Box */}
      <div className="p-4 border-t border-[#1e2030] bg-[#11121c]">
        <form onSubmit={handleSubmit} className="flex items-center gap-2">
          <input
            type="text"
            value={inputValue}
            onChange={(e) => setInputValue(e.target.value)}
            placeholder={
              isExecuting
                ? 'Dex is executing plan...'
                : isAssistantActive
                ? 'Voice Assistant listening (F9)...'
                : isDictationActive
                ? 'Dictation active (F8)...'
                : 'Ask Dex to analyze, plan, or control Windows (F9 for voice)...'
            }
            disabled={isExecuting}
            className="flex-1 px-4 py-2.5 rounded-xl bg-[#181928] border border-[#2c2f48] focus:border-violet-500 focus:outline-none text-xs text-gray-100 placeholder-gray-500 transition-colors disabled:opacity-50"
          />

          {/* Voice Assistant Toggle Button (F9) */}
          <button
            type="button"
            onClick={handleAssistantToggle}
            className={`p-2.5 rounded-xl border transition-all flex items-center justify-center shrink-0 ${
              isAssistantActive
                ? 'bg-violet-600 text-white border-violet-400 shadow-lg shadow-violet-600/40 animate-pulse'
                : 'bg-[#181928] hover:bg-[#23263b] text-gray-400 hover:text-violet-300 border-[#2c2f48]'
            }`}
            title={isAssistantActive ? 'Stop voice assistant' : 'Start Voice Assistant (F9)'}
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
          >
            {isDictationActive ? <MicOff className="w-4 h-4" /> : <Mic className="w-4 h-4" />}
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

      <ApprovalModal />
    </div>
  );
};
