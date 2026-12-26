// Sidebar Navigation Component

import React, { useEffect, useRef } from 'react';
import { MessageSquare, Network, Settings, Database, Clock, Activity, Bot, Compass, MessageCircle, Zap, History } from 'lucide-react';
import { PetCanvas } from '../features/pet/PetCanvas';
import { usePetStore, type PetMood } from '../stores/petStore';
import { useProactiveStore } from '../stores/proactiveStore';
import { useExecutionStore } from '../stores/executionStore';
import { useVoiceStore } from '../stores/voiceStore';

export type TabType = 'chat' | 'graph' | 'skills' | 'timeline' | 'history' | 'agents' | 'context' | 'memory' | 'scheduler' | 'settings' | 'diagnostics';

interface SidebarProps {
  activeTab: TabType;
  setActiveTab: (tab: TabType) => void;
}

export const Sidebar: React.FC<SidebarProps> = ({ activeTab, setActiveTab }) => {
  const mood = usePetStore((s) => s.mood);
  const setStoreMood = usePetStore((s) => s.setMood);
  // Footer status reflects real store state, not a hardcoded claim.
  const execError = useExecutionStore((s) => s.error);
  const voiceError = useVoiceStore((s) => s.error);
  const hasError = Boolean(execError || voiceError);
  const { petState } = useProactiveStore(); // Removed fetchPetState - now handled centrally

  // Sync pet-store mood ONLY when the backend proactive mood actually
  // changes. The previous effect depended on both moods, so execution-
  // driven petStore changes (e.g. 'working') were immediately clobbered
  // back to the proactive 'idle'. Backend expressions are mapped onto
  // the PetMood union instead of an unchecked cast.
  const prevProactiveMoodRef = useRef<string | undefined>(petState.mood);
  useEffect(() => {
    const next = petState.mood;
    if (!next || next === prevProactiveMoodRef.current) return;
    prevProactiveMoodRef.current = next;
    const mapped: Record<string, PetMood> = {
      idle: 'idle',
      thinking: 'thinking',
      working: 'working',
      happy: 'happy',
      celebrating: 'happy',
      annoyed: 'annoyed',
      speaking: 'speaking',
      sleeping: 'sleeping',
      error: 'error',
      alert: 'thinking',
    };
    const mood = mapped[next];
    if (mood) setStoreMood(mood);
  }, [petState.mood, setStoreMood]);

  return (
    <div className="w-64 bg-[#11121c] border-r border-[#1e2030] flex flex-col justify-between p-3 select-none">
      {/* Header & Character Presence */}
      <div className="space-y-4">
        {/* Character Card */}
        <div className="p-3.5 rounded-2xl bg-[#171827] border border-[#26283d] flex flex-col items-center justify-center text-center shadow-lg relative overflow-hidden">
          <div className="absolute -top-6 -right-6 w-24 h-24 bg-violet-600/10 rounded-full blur-xl pointer-events-none" />

          {/* Living Speech Bubble */}
          {petState.speech_bubble && (
            <div className="mb-2 px-2.5 py-1 rounded-xl bg-violet-600/25 border border-violet-500/40 text-[11px] text-violet-200 font-medium animate-bounce flex items-center gap-1 shadow-md">
              <MessageCircle className="w-3 h-3 text-violet-300 shrink-0" />
              <span className="truncate max-w-[170px]">{petState.speech_bubble}</span>
            </div>
          )}

          {/* Mini Cyber Cat variant fits the compact sidebar card. */}
          <PetCanvas size={110} mini />
          <div className="mt-1">
            <h2 className="text-sm font-bold text-gray-100 flex items-center justify-center gap-1.5">
              <span>Dex</span>
              <span className="w-1.5 h-1.5 rounded-full bg-violet-400 animate-pulse" />
            </h2>
            <p className="text-[10px] text-violet-300/80 capitalize font-mono tracking-wider">
              {petState.mood || mood}
            </p>
          </div>
        </div>

        {/* Navigation Tabs */}
        <nav className="space-y-1">
          <button
            onClick={() => setActiveTab('chat')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'chat'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <MessageSquare className="w-4 h-4" />
            <span>Chat & Execution</span>
          </button>

          <button
            onClick={() => setActiveTab('skills')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'skills'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Zap className="w-4 h-4 text-amber-400" />
            <span>Skills & Self-Engine</span>
          </button>

          <button
            onClick={() => setActiveTab('graph')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'graph'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Network className="w-4 h-4" />
            <span>Visual Execution Graph</span>
          </button>

          <button
            onClick={() => setActiveTab('timeline')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'timeline'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Clock className="w-4 h-4" />
            <span>Activity Timeline</span>
          </button>

          <button
            onClick={() => setActiveTab('history')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'history'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <History className="w-4 h-4" />
            <span>Execution History</span>
          </button>

          <button
            onClick={() => setActiveTab('agents')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'agents'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Bot className="w-4 h-4" />
            <span>Coding Agents</span>
          </button>

          <button
            onClick={() => setActiveTab('context')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'context'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Compass className="w-4 h-4 text-cyan-400" />
            <span>Context & Styling</span>
          </button>

          <button
            onClick={() => setActiveTab('scheduler')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'scheduler'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Clock className="w-4 h-4 text-amber-400" />
            <span>Scheduled Tasks</span>
          </button>

          <button
            onClick={() => setActiveTab('memory')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'memory'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Database className="w-4 h-4" />
            <span>Semantic Memory</span>
          </button>

          <button
            onClick={() => setActiveTab('diagnostics')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'diagnostics'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Activity className="w-4 h-4" />
            <span>Attention Diagnostics</span>
          </button>

          <button
            onClick={() => setActiveTab('settings')}
            className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-medium transition-colors ${
              activeTab === 'settings'
                ? 'bg-violet-600/15 text-violet-300 border border-violet-500/30'
                : 'text-gray-400 hover:text-gray-200 hover:bg-[#181926]'
            }`}
          >
            <Settings className="w-4 h-4" />
            <span>Settings & Dictation</span>
          </button>
        </nav>
      </div>

      {/* Footer Info — bound to real error state, never a canned claim */}
      <div className="p-2.5 rounded-xl bg-[#151624] border border-[#202235] text-[10px] text-gray-500 flex items-center justify-between">
        <span className="font-mono">v0.3.0 Release</span>
        <span className={`${hasError ? 'text-rose-400' : 'text-emerald-400'} flex items-center gap-1`}>
          <span className={`w-1.5 h-1.5 rounded-full ${hasError ? 'bg-rose-400' : 'bg-emerald-400'}`} />
          {hasError ? 'Attention needed' : 'Ready'}
        </span>
      </div>
    </div>
  );
};
