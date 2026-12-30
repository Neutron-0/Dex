// Dex Reusable UI Component Library
// Restrained, accessible, token-driven primitives built on React, Tailwind, and Lucide.

import React, { useEffect, useId, useRef } from 'react';
import { AlertCircle, CheckCircle2, Info, Loader2, X } from 'lucide-react';
import { create } from 'zustand';

// ----------------------------------------------------------------------------
// Button & IconButton
// ----------------------------------------------------------------------------

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';
export type ButtonSize = 'sm' | 'md' | 'lg';

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  leftIcon?: React.ReactNode;
  rightIcon?: React.ReactNode;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
  primary:
    'bg-[var(--accent)] hover:bg-[var(--accent-hover)] text-[var(--accent-fg)] border border-transparent shadow-[var(--shadow-sm)]',
  secondary:
    'bg-[var(--bg-elevated)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)] border border-[var(--border-subtle)]',
  ghost:
    'bg-transparent hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] border border-transparent',
  danger:
    'bg-[var(--error-soft)] hover:bg-[var(--error)]/20 text-[var(--error)] border border-[var(--error-border)]',
};

const SIZE_CLASSES: Record<ButtonSize, string> = {
  sm: 'h-7 px-2.5 text-xs gap-1.5 rounded-[var(--radius-sm)]',
  md: 'h-9 px-3.5 text-[13px] gap-2 rounded-[var(--radius-md)]',
  lg: 'h-10 px-4 text-sm gap-2 rounded-[var(--radius-md)]',
};

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  (
    {
      variant = 'secondary',
      size = 'md',
      loading = false,
      disabled,
      leftIcon,
      rightIcon,
      className = '',
      children,
      type = 'button',
      ...rest
    },
    ref
  ) => (
    <button
      ref={ref}
      type={type}
      disabled={disabled || loading}
      className={`inline-flex items-center justify-center font-medium transition-colors duration-[var(--duration-fast)] cursor-pointer disabled:opacity-55 disabled:cursor-not-allowed select-none whitespace-nowrap ${VARIANT_CLASSES[variant]} ${SIZE_CLASSES[size]} ${className}`}
      {...rest}
    >
      {loading ? <Loader2 className="w-3.5 h-3.5 animate-spin shrink-0" /> : leftIcon}
      {children}
      {!loading && rightIcon}
    </button>
  )
);
Button.displayName = 'Button';

export interface IconButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  'aria-label': string;
  variant?: ButtonVariant;
  size?: 'sm' | 'md' | 'lg';
  active?: boolean;
}

const ICON_SIZE_CLASSES = {
  sm: 'w-7 h-7 rounded-[var(--radius-sm)]',
  md: 'w-8 h-8 rounded-[var(--radius-md)]',
  lg: 'w-10 h-10 rounded-[var(--radius-md)]',
};

export const IconButton = React.forwardRef<HTMLButtonElement, IconButtonProps>(
  ({ variant = 'ghost', size = 'md', active = false, className = '', type = 'button', children, ...rest }, ref) => (
    <button
      ref={ref}
      type={type}
      className={`inline-flex items-center justify-center transition-colors duration-[var(--duration-fast)] cursor-pointer disabled:opacity-55 disabled:cursor-not-allowed shrink-0 ${
        active
          ? 'bg-[var(--accent-soft)] text-[var(--accent)] border border-[var(--accent-border)]'
          : VARIANT_CLASSES[variant]
      } ${ICON_SIZE_CLASSES[size]} ${className}`}
      {...rest}
    >
      {children}
    </button>
  )
);
IconButton.displayName = 'IconButton';

// ----------------------------------------------------------------------------
// Input, Textarea, Select, Switch
// ----------------------------------------------------------------------------

export interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  label?: string;
  hint?: string;
  error?: string;
  leftSlot?: React.ReactNode;
}

export const Input = React.forwardRef<HTMLInputElement, InputProps>(
  ({ label, hint, error, leftSlot, id, className = '', ...rest }, ref) => {
    const autoId = useId();
    const inputId = id ?? autoId;
    return (
      <div className="space-y-1.5 w-full">
        {label && (
          <label htmlFor={inputId} className="block text-[13px] font-medium text-[var(--text-primary)]">
            {label}
          </label>
        )}
        <div className="relative flex items-center">
          {leftSlot && (
            <span className="absolute left-3 text-[var(--text-muted)] pointer-events-none flex items-center">
              {leftSlot}
            </span>
          )}
          <input
            ref={ref}
            id={inputId}
            className={`w-full h-9 ${leftSlot ? 'pl-9' : 'px-3'} pr-3 rounded-[var(--radius-md)] bg-[var(--bg-input)] border ${
              error ? 'border-[var(--error)]' : 'border-[var(--border-subtle)] focus:border-[var(--accent)]'
            } text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] transition-colors outline-none disabled:opacity-50 ${className}`}
            {...rest}
          />
        </div>
        {error ? (
          <p className="text-xs text-[var(--error)]">{error}</p>
        ) : hint ? (
          <p className="text-xs text-[var(--text-muted)]">{hint}</p>
        ) : null}
      </div>
    );
  }
);
Input.displayName = 'Input';

export interface TextareaProps extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  label?: string;
  hint?: string;
  error?: string;
}

export const Textarea = React.forwardRef<HTMLTextAreaElement, TextareaProps>(
  ({ label, hint, error, id, className = '', ...rest }, ref) => {
    const autoId = useId();
    const inputId = id ?? autoId;
    return (
      <div className="space-y-1.5 w-full">
        {label && (
          <label htmlFor={inputId} className="block text-[13px] font-medium text-[var(--text-primary)]">
            {label}
          </label>
        )}
        <textarea
          ref={ref}
          id={inputId}
          className={`w-full px-3 py-2.5 rounded-[var(--radius-md)] bg-[var(--bg-input)] border ${
            error ? 'border-[var(--error)]' : 'border-[var(--border-subtle)] focus:border-[var(--accent)]'
          } text-[13px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] transition-colors outline-none disabled:opacity-50 resize-y ${className}`}
          {...rest}
        />
        {error ? (
          <p className="text-xs text-[var(--error)]">{error}</p>
        ) : hint ? (
          <p className="text-xs text-[var(--text-muted)]">{hint}</p>
        ) : null}
      </div>
    );
  }
);
Textarea.displayName = 'Textarea';

export interface SelectProps extends React.SelectHTMLAttributes<HTMLSelectElement> {
  label?: string;
  hint?: string;
}

export const Select = React.forwardRef<HTMLSelectElement, SelectProps>(
  ({ label, hint, id, className = '', children, ...rest }, ref) => {
    const autoId = useId();
    const selectId = id ?? autoId;
    return (
      <div className="space-y-1.5 w-full">
        {label && (
          <label htmlFor={selectId} className="block text-[13px] font-medium text-[var(--text-primary)]">
            {label}
          </label>
        )}
        <select
          ref={ref}
          id={selectId}
          className={`w-full h-9 px-3 rounded-[var(--radius-md)] bg-[var(--bg-input)] border border-[var(--border-subtle)] focus:border-[var(--accent)] text-[13px] text-[var(--text-primary)] transition-colors outline-none disabled:opacity-50 ${className}`}
          {...rest}
        >
          {children}
        </select>
        {hint && <p className="text-xs text-[var(--text-muted)]">{hint}</p>}
      </div>
    );
  }
);
Select.displayName = 'Select';

export interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  description?: string;
  disabled?: boolean;
  id?: string;
}

export const Switch: React.FC<SwitchProps> = ({
  checked,
  onChange,
  label,
  description,
  disabled = false,
  id,
}) => {
  const autoId = useId();
  const switchId = id ?? autoId;
  return (
    <div className="flex items-start justify-between gap-4 py-2">
      <label htmlFor={switchId} className={`flex-1 ${disabled ? 'opacity-50' : 'cursor-pointer'}`}>
        <div className="text-[13px] font-medium text-[var(--text-primary)]">{label}</div>
        {description && <div className="text-xs text-[var(--text-muted)] mt-0.5 leading-relaxed">{description}</div>}
      </label>
      <button
        id={switchId}
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors duration-[var(--duration-fast)] cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed ${
          checked
            ? 'bg-[var(--accent)] border-[var(--accent)]'
            : 'bg-[var(--bg-elevated)] border-[var(--border-strong)]'
        }`}
      >
        <span
          className={`inline-block h-3.5 w-3.5 rounded-full bg-white shadow-sm transition-transform duration-[var(--duration-fast)] ${
            checked ? 'translate-x-[18px]' : 'translate-x-[3px]'
          }`}
        />
      </button>
    </div>
  );
};

// ----------------------------------------------------------------------------
// Native Modal Dialog (<dialog showModal()>)
// ----------------------------------------------------------------------------

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  titleId: string;
  lightDismiss?: boolean;
  children: React.ReactNode;
  className?: string;
}

export const Dialog: React.FC<DialogProps> = ({
  open,
  onClose,
  titleId,
  lightDismiss = false,
  children,
  className = 'w-full max-w-md',
}) => {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const closingFromPropRef = useRef(false);

  useEffect(() => {
    const el = dialogRef.current;
    if (!el) return;
    if (open) {
      closingFromPropRef.current = false;
      previousFocusRef.current =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;
      if (!el.open && typeof el.showModal === 'function') {
        el.showModal();
      }
    } else {
      if (el.open && typeof el.close === 'function') {
        closingFromPropRef.current = true;
        el.close();
      }
      if (previousFocusRef.current && previousFocusRef.current.isConnected) {
        previousFocusRef.current.focus();
      }
      previousFocusRef.current = null;
    }
  }, [open]);

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      onClose={(e) => {
        e.currentTarget.returnValue = '';
        if (closingFromPropRef.current) {
          closingFromPropRef.current = false;
          return;
        }
        onClose();
      }}
      onClick={(e) => {
        if (!lightDismiss || !open) return;
        const r = e.currentTarget.getBoundingClientRect();
        const outside =
          e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
        if (outside) onClose();
      }}
      className="m-auto"
    >
      {open ? (
        <div
          className={`bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-[var(--radius-xl)] shadow-[var(--shadow-lg)] p-6 text-[var(--text-primary)] ${className}`}
        >
          {children}
        </div>
      ) : null}
    </dialog>
  );
};

// ----------------------------------------------------------------------------
// Badges, Status Indicators, Section Headings, Empty States, Kbd, Errors
// ----------------------------------------------------------------------------

export type Tone = 'neutral' | 'accent' | 'success' | 'warning' | 'error' | 'info';

const TONE_STYLES: Record<Tone, string> = {
  neutral: 'bg-[var(--bg-elevated)] text-[var(--text-secondary)] border-[var(--border-subtle)]',
  accent: 'bg-[var(--accent-soft)] text-[var(--accent)] border-[var(--accent-border)]',
  success: 'bg-[var(--success-soft)] text-[var(--success)] border-[var(--success-border)]',
  warning: 'bg-[var(--warning-soft)] text-[var(--warning)] border-[var(--warning-border)]',
  error: 'bg-[var(--error-soft)] text-[var(--error)] border-[var(--error-border)]',
  info: 'bg-[var(--info-soft)] text-[var(--info)] border-[var(--info-border)]',
};

export const Badge: React.FC<{
  tone?: Tone;
  children: React.ReactNode;
  className?: string;
}> = ({ tone = 'neutral', children, className = '' }) => (
  <span
    className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-[var(--radius-full)] border text-[11px] font-medium leading-tight ${TONE_STYLES[tone]} ${className}`}
  >
    {children}
  </span>
);

export const StatusIndicator: React.FC<{
  tone?: Tone;
  label: string;
  pulse?: boolean;
}> = ({ tone = 'neutral', label, pulse = false }) => {
  const dotColor: Record<Tone, string> = {
    neutral: 'bg-[var(--text-muted)]',
    accent: 'bg-[var(--accent)]',
    success: 'bg-[var(--success)]',
    warning: 'bg-[var(--warning)]',
    error: 'bg-[var(--error)]',
    info: 'bg-[var(--info)]',
  };
  return (
    <span className="inline-flex items-center gap-1.5 text-xs text-[var(--text-secondary)]">
      <span
        aria-hidden="true"
        className={`w-2 h-2 rounded-full shrink-0 ${dotColor[tone]} ${pulse ? 'animate-pulse' : ''}`}
      />
      <span>{label}</span>
    </span>
  );
};

export const SectionHeading: React.FC<{
  title: string;
  description?: string;
  action?: React.ReactNode;
}> = ({ title, description, action }) => (
  <div className="flex items-start justify-between gap-4 pb-3 border-b border-[var(--border-subtle)]">
    <div>
      <h2 className="text-base font-semibold text-[var(--text-primary)] tracking-tight">{title}</h2>
      {description && <p className="text-[13px] text-[var(--text-secondary)] mt-0.5">{description}</p>}
    </div>
    {action && <div className="shrink-0">{action}</div>}
  </div>
);

export const EmptyState: React.FC<{
  icon: React.ReactNode;
  title: string;
  description: string;
  action?: React.ReactNode;
}> = ({ icon, title, description, action }) => (
  <div className="flex flex-col items-center justify-center text-center py-14 px-6 max-w-md mx-auto">
    <div className="w-11 h-11 rounded-[var(--radius-lg)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex items-center justify-center text-[var(--text-muted)] mb-4">
      {icon}
    </div>
    <h3 className="text-sm font-semibold text-[var(--text-primary)]">{title}</h3>
    <p className="text-[13px] text-[var(--text-secondary)] mt-1.5 leading-relaxed">{description}</p>
    {action && <div className="mt-4">{action}</div>}
  </div>
);

export const ErrorBanner: React.FC<{
  message: string;
  action?: React.ReactNode;
  onDismiss?: () => void;
}> = ({ message, action, onDismiss }) => (
  <div
    role="alert"
    className="flex items-center gap-2.5 px-3.5 py-2.5 rounded-[var(--radius-md)] bg-[var(--error-soft)] border border-[var(--error-border)] text-[var(--error)] text-[13px]"
  >
    <AlertCircle className="w-4 h-4 shrink-0" />
    <span className="flex-1 min-w-0 break-words">{message}</span>
    {action}
    {onDismiss && (
      <button
        type="button"
        onClick={onDismiss}
        aria-label="Dismiss error"
        className="p-1 rounded hover:bg-black/10 dark:hover:bg-white/10"
      >
        <X className="w-3.5 h-3.5" />
      </button>
    )}
  </div>
);

export const Kbd: React.FC<{ children: React.ReactNode; className?: string }> = ({
  children,
  className = '',
}) => (
  <kbd
    className={`inline-flex items-center px-1.5 py-0.5 text-[11px] font-mono font-medium rounded-[var(--radius-sm)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[var(--text-secondary)] ${className}`}
  >
    {children}
  </kbd>
);

// ----------------------------------------------------------------------------
// Toast Notifications
// ----------------------------------------------------------------------------

export interface ToastItem {
  id: string;
  title: string;
  tone?: 'info' | 'success' | 'warning' | 'error';
}

interface ToastStore {
  toasts: ToastItem[];
  push: (title: string, tone?: ToastItem['tone']) => void;
  dismiss: (id: string) => void;
}

export const useToastStore = create<ToastStore>((set) => ({
  toasts: [],
  push: (title, tone = 'info') => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    set((s) => ({ toasts: [...s.toasts.slice(-3), { id, title, tone }] }));
    if (typeof window !== 'undefined') {
      window.setTimeout(() => {
        set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) }));
      }, 3500);
    }
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));

export const ToastContainer: React.FC = () => {
  const toasts = useToastStore((s) => s.toasts);
  const dismiss = useToastStore((s) => s.dismiss);
  if (toasts.length === 0) return null;

  return (
    <div
      aria-live="polite"
      className="fixed bottom-4 right-4 z-[60] flex flex-col gap-2 pointer-events-none max-w-sm"
    >
      {toasts.map((t) => (
        <div
          key={t.id}
          className="pointer-events-auto flex items-center gap-2.5 px-3.5 py-2.5 rounded-[var(--radius-md)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] shadow-[var(--shadow-md)] text-[13px] text-[var(--text-primary)]"
        >
          {t.tone === 'success' ? (
            <CheckCircle2 className="w-4 h-4 text-[var(--success)] shrink-0" />
          ) : t.tone === 'error' ? (
            <AlertCircle className="w-4 h-4 text-[var(--error)] shrink-0" />
          ) : (
            <Info className="w-4 h-4 text-[var(--info)] shrink-0" />
          )}
          <span className="flex-1">{t.title}</span>
          <button
            type="button"
            onClick={() => dismiss(t.id)}
            aria-label="Dismiss notification"
            className="p-0.5 text-[var(--text-muted)] hover:text-[var(--text-primary)]"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      ))}
    </div>
  );
};
