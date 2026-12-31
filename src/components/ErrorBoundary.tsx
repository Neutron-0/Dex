// React Error Boundary Component
// Prevents white-screen crashes and provides graceful recovery UI for tabs and views

import React, { Component, ErrorInfo, ReactNode } from 'react';
import { AlertTriangle, RefreshCw } from 'lucide-react';

interface ErrorBoundaryProps {
  children: ReactNode;
  fallbackTitle?: string;
  onReset?: () => void;
}

interface ErrorBoundaryState {
  hasError: boolean;
  error: Error | null;
  errorInfo: ErrorInfo | null;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = {
      hasError: false,
      error: null,
      errorInfo: null,
    };
  }

  static getDerivedStateFromError(error: Error): Partial<ErrorBoundaryState> {
    return { hasError: true, error };
  }

  componentDidCatch(error: Error, errorInfo: ErrorInfo): void {
    this.setState({ errorInfo });
    console.error('[Dex Error Boundary Caught]:', error, errorInfo);
  }

  handleReset = (): void => {
    this.setState({ hasError: false, error: null, errorInfo: null });
    if (this.props.onReset) {
      this.props.onReset();
    }
  };

  render(): ReactNode {
    if (this.state.hasError) {
      return (
        <div className="flex flex-col items-center justify-center h-full w-full p-8 text-center bg-[var(--bg-app)] select-none">
          <div className="p-4 rounded-2xl bg-rose-500/10 border border-rose-500/20 text-rose-400 mb-4 shadow-lg">
            <AlertTriangle className="w-8 h-8 mx-auto" />
          </div>
          <h2 className="text-sm font-bold text-gray-100 mb-1">
            {this.props.fallbackTitle || 'Something went wrong in this view'}
          </h2>
          <p className="text-xs text-gray-400 max-w-md mb-4 leading-relaxed">
            {this.state.error?.message || 'An unexpected rendering error occurred.'}
          </p>

          <div className="flex items-center gap-3">
            <button
              onClick={this.handleReset}
              className="flex items-center gap-2 px-4 py-2 rounded-xl bg-[var(--accent-soft)] hover:bg-[var(--accent-soft)] text-white text-xs font-semibold shadow-lg shadow-[var(--accent)] transition-all cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              <span>Retry View</span>
            </button>
            <button
              onClick={() => window.location.reload()}
              className="flex items-center gap-2 px-4 py-2 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-elevated)] text-gray-300 text-xs font-medium border border-[var(--border-subtle)] transition-colors cursor-pointer"
            >
              <span>Reload App</span>
            </button>
          </div>

          {process.env.NODE_ENV !== 'production' && this.state.errorInfo && (
            <details className="mt-6 text-left max-w-lg w-full bg-[var(--bg-elevated)] border border-[var(--border-subtle)] rounded-xl p-3 text-[10px] font-mono text-gray-400 overflow-x-auto">
              <summary className="cursor-pointer text-gray-300 font-semibold mb-1">
                Component Stack Trace
              </summary>
              <pre className="whitespace-pre-wrap">{this.state.errorInfo.componentStack}</pre>
            </details>
          )}
        </div>
      );
    }

    return this.props.children;
  }
}
