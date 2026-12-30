// Proactive Suggestions Feed Component
// Compact, token-themed suggestion bar shown on Assistant Home.

import React, { useEffect } from 'react';
import { Bot, Check, ShieldAlert, Sparkles, Terminal, X } from 'lucide-react';
import { useProactiveStore } from '../../stores/proactiveStore';
import { useExecutionStore } from '../../stores/executionStore';
import type { SuggestionSource, SuggestionUrgency } from '../../types/proactive';
import { Badge, Button, ErrorBanner, IconButton } from '../../components/ui';

export const ProactiveSuggestionsFeed: React.FC = () => {
  const { suggestions, error, fetchSuggestions, dismissSuggestion, acceptSuggestion } =
    useProactiveStore();
  const { startExecution, isExecuting } = useExecutionStore();

  useEffect(() => {
    void fetchSuggestions();
    const interval = setInterval(() => {
      void fetchSuggestions();
    }, 10000);
    return () => clearInterval(interval);
  }, [fetchSuggestions]);

  if (suggestions.length === 0 && !error) return null;

  const handleAccept = async (id: string) => {
    if (isExecuting) return;
    const goal = await acceptSuggestion(id);
    if (!goal) return;
    try {
      await startExecution(goal);
    } catch {
      return;
    }
    await dismissSuggestion(id);
  };

  const getSourceIcon = (source: SuggestionSource) => {
    switch (source) {
      case 'coding_agent':
        return <Bot className="w-4 h-4 text-[var(--info)] shrink-0" />;
      case 'execution':
        return <Terminal className="w-4 h-4 text-[var(--accent)] shrink-0" />;
      default:
        return <Sparkles className="w-4 h-4 text-[var(--accent)] shrink-0" />;
    }
  };

  const getUrgencyBadge = (urgency: SuggestionUrgency) => {
    if (urgency === 'high') {
      return (
        <Badge tone="error">
          <ShieldAlert className="w-3 h-3" /> Urgent
        </Badge>
      );
    }
    if (urgency === 'medium') {
      return <Badge tone="warning">Attention</Badge>;
    }
    return <Badge tone="neutral">Suggestion</Badge>;
  };

  return (
    <div className="px-6 pt-3 space-y-2 max-w-2xl w-full mx-auto">
      {error && <ErrorBanner message={`Suggestion action failed: ${error}`} />}
      {suggestions.map((suggestion) => (
        <div
          key={suggestion.id}
          className="flex items-center justify-between gap-3 px-3.5 py-2.5 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] shadow-[var(--shadow-sm)]"
        >
          <div className="flex items-center gap-2.5 min-w-0 flex-1">
            {getSourceIcon(suggestion.source)}
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2">
                <span className="text-[13px] font-medium text-[var(--text-primary)] truncate">
                  {suggestion.title}
                </span>
                {getUrgencyBadge(suggestion.urgency)}
              </div>
              <p className="text-xs text-[var(--text-secondary)] truncate mt-0.5">
                {suggestion.description}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            {suggestion.action_goal && (
              <Button
                size="sm"
                variant="secondary"
                disabled={isExecuting}
                leftIcon={<Check className="w-3.5 h-3.5" />}
                onClick={() => void handleAccept(suggestion.id)}
              >
                Run
              </Button>
            )}
            <IconButton
              size="sm"
              aria-label="Dismiss suggestion"
              title="Dismiss"
              onClick={() => void dismissSuggestion(suggestion.id)}
            >
              <X className="w-3.5 h-3.5" />
            </IconButton>
          </div>
        </div>
      ))}
    </div>
  );
};
