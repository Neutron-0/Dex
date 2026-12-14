// Proactive Suggestions Feed Component (Phase 10)

import React, { useEffect } from 'react';
import { Sparkles, X, Check, Bot, Terminal, ShieldAlert } from 'lucide-react';
import { useProactiveStore } from '../../stores/proactiveStore';
import { useExecutionStore } from '../../stores/executionStore';
import type { SuggestionSource, SuggestionUrgency } from '../../types/proactive';

export const ProactiveSuggestionsFeed: React.FC = () => {
  const { suggestions, error, fetchSuggestions, dismissSuggestion, acceptSuggestion } =
    useProactiveStore();
  const { startExecution, isExecuting } = useExecutionStore();

  useEffect(() => {
    void fetchSuggestions();
    const interval = setInterval(() => {
      void fetchSuggestions();
    }, 4000);
    return () => clearInterval(interval);
  }, [fetchSuggestions]);

  if (suggestions.length === 0 && !error) return null;

  const handleAccept = async (id: string) => {
    // The suggestion is dismissed only AFTER the run starts: dismissing
    // first lost it whenever the start was refused (another run active,
    // provider unavailable, backend refused).
    if (isExecuting) return;
    const goal = await acceptSuggestion(id);
    if (!goal) return;
    try {
      await startExecution(goal);
    } catch {
      // Start refused (e.g. a run began meanwhile); executionStore records
      // the error and the suggestion stays in the feed for a retry.
      return;
    }
    await dismissSuggestion(id);
  };

  const getSourceIcon = (source: SuggestionSource) => {
    switch (source) {
      case 'coding_agent':
        return <Bot className="w-3.5 h-3.5 text-cyan-400" />;
      case 'execution':
        return <Terminal className="w-3.5 h-3.5 text-violet-400" />;
      default:
        return <Sparkles className="w-3.5 h-3.5 text-amber-400" />;
    }
  };

  const getUrgencyBadge = (urgency: SuggestionUrgency) => {
    switch (urgency) {
      case 'high':
        return (
          <span className="text-[9px] px-1.5 py-0.5 rounded bg-rose-500/20 text-rose-300 border border-rose-500/30 flex items-center gap-1 font-semibold">
            <ShieldAlert className="w-2.5 h-2.5" />
            Urgent
          </span>
        );
      case 'medium':
        return (
          <span className="text-[9px] px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300 border border-amber-500/30 font-medium">
            Attention
          </span>
        );
      default:
        return (
          <span className="text-[9px] px-1.5 py-0.5 rounded bg-violet-500/20 text-violet-300 border border-violet-500/30 font-medium">
            Suggestion
          </span>
        );
    }
  };

  return (
    <div className="p-3 space-y-2">
      {error && (
        <div className="p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-rose-300 text-[11px]">
          Suggestion action failed: {error}
        </div>
      )}
      {suggestions.map((suggestion) => (
        <div
          key={suggestion.id}
          className="p-3.5 rounded-2xl bg-[#171827] border border-[#2b2e46] shadow-xl space-y-2 transition-all hover:border-violet-500/50"
        >
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              {getSourceIcon(suggestion.source)}
              <span className="text-xs font-bold text-gray-100">{suggestion.title}</span>
            </div>
            <div className="flex items-center gap-2">
              {getUrgencyBadge(suggestion.urgency)}
              <button
                type="button"
                onClick={() => void dismissSuggestion(suggestion.id)}
                className="text-gray-500 hover:text-gray-300 p-0.5 transition-colors"
                title="Dismiss"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          <p className="text-[11px] text-gray-300 leading-relaxed">{suggestion.description}</p>

          <div className="flex items-center justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={() => void dismissSuggestion(suggestion.id)}
              className="px-2.5 py-1 rounded-lg bg-[#1e2033] hover:bg-[#272942] text-gray-400 text-[11px] font-medium transition-colors"
            >
              Dismiss
            </button>

            {suggestion.action_goal && (
              <button
                type="button"
                onClick={() => void handleAccept(suggestion.id)}
                className="flex items-center gap-1 px-3 py-1 rounded-lg bg-violet-600 hover:bg-violet-500 text-white text-[11px] font-semibold transition-colors shadow-sm"
              >
                <Check className="w-3 h-3" />
                <span>Accept</span>
              </button>
            )}
          </div>
        </div>
      ))}
    </div>
  );
};
