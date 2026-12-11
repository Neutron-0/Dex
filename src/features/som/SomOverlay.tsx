//! Set-of-Mark (SOM) Numbered Badge & Visual HUD Overlay
//!
//! Overlays high-contrast numbered badges, glowing target halos, and cursor crosshairs over active desktop applications.

import React, { useState, useEffect } from 'react';
import { useVoiceStore } from '../../stores/voiceStore';
import { safeListen, isTauri } from '../../services/tauriBridge';

interface HighlightTarget {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  label?: string;
}

interface PointTarget {
  id: string;
  x: number;
  y: number;
  label?: string;
}

export const SomOverlay: React.FC = () => {
  const { somBadges, clearSomBadges } = useVoiceStore();
  const [highlights, setHighlights] = useState<HighlightTarget[]>([]);
  const [points, setPoints] = useState<PointTarget[]>([]);

  useEffect(() => {
    let unlistenHighlight: (() => void) | undefined;
    let unlistenPoint: (() => void) | undefined;
    let cancelled = false;
    const timers: ReturnType<typeof setTimeout>[] = [];

    const setupListeners = async () => {
      unlistenHighlight = await safeListen<HighlightTarget>('overlay:highlight', (event) => {
        if (cancelled) return;
        const item = { ...event.payload, id: `hl-${Date.now()}-${Math.random()}` };
        setHighlights((prev) => [...prev, item]);
        timers.push(setTimeout(() => {
          setHighlights((prev) => prev.filter((h) => h.id !== item.id));
        }, 2000));
      });
      if (cancelled) {
        unlistenHighlight?.();
        return;
      }

      unlistenPoint = await safeListen<PointTarget>('overlay:point', (event) => {
        if (cancelled) return;
        const item = { ...event.payload, id: `pt-${Date.now()}-${Math.random()}` };
        setPoints((prev) => [...prev, item]);
        timers.push(setTimeout(() => {
          setPoints((prev) => prev.filter((p) => p.id !== item.id));
        }, 1500));
      });
      if (cancelled) unlistenPoint?.();
    };

    void setupListeners();

    return () => {
      cancelled = true;
      timers.forEach(clearTimeout);
      if (unlistenHighlight) unlistenHighlight();
      if (unlistenPoint) unlistenPoint();
    };
  }, []);

  const hasContent = (somBadges && somBadges.length > 0) || highlights.length > 0 || points.length > 0;

  useEffect(() => {
    const syncWindow = async () => {
      if (isTauri()) {
        try {
          const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
          const win = getCurrentWebviewWindow();
          if (hasContent) {
            await win.show();
          } else {
            await win.hide();
          }
        } catch {
          // ignore
        }
      }
    };
    void syncWindow();
  }, [hasContent]);

  if (!hasContent) {
    return null;
  }

  return (
    <div className="fixed inset-0 pointer-events-none z-[9999] select-none overflow-hidden">
      {/* Set-of-Mark active indicator */}
      {somBadges && somBadges.length > 0 && (
        <div className="absolute top-4 right-4 pointer-events-auto flex items-center gap-2 px-3 py-1.5 rounded-xl bg-neutral-900/90 border border-amber-500/40 shadow-xl backdrop-blur-md">
          <span className="w-2 h-2 rounded-full bg-amber-400 animate-ping" />
          <span className="text-xs font-semibold text-amber-300">
            Set-of-Mark Grid Active ({somBadges.length} targets)
          </span>
          <button
            onClick={clearSomBadges}
            className="ml-2 text-xs text-neutral-400 hover:text-neutral-200 px-1.5 py-0.5 rounded bg-neutral-800"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* Target Halo Highlight Boxes */}
      {highlights.map((h) => (
        <div
          key={h.id}
          style={{
            left: `${h.x}px`,
            top: `${h.y}px`,
            width: `${h.width}px`,
            height: `${h.height}px`,
          }}
          className="absolute border-2 border-cyan-400 bg-cyan-500/15 rounded-md shadow-[0_0_15px_rgba(34,211,238,0.6)] animate-pulse transition-all duration-200"
        >
          {h.label && (
            <span className="absolute -top-6 left-0 px-2 py-0.5 text-[10px] font-bold text-neutral-950 bg-cyan-400 rounded shadow-md whitespace-nowrap">
              {h.label}
            </span>
          )}
        </div>
      ))}

      {/* Pulsing Cursor Point Crosshairs */}
      {points.map((p) => (
        <div
          key={p.id}
          style={{
            left: `${p.x}px`,
            top: `${p.y}px`,
            transform: 'translate(-50%, -50%)',
          }}
          className="absolute pointer-events-none"
        >
          <div className="w-8 h-8 rounded-full border-2 border-cyan-400 bg-cyan-400/20 animate-ping absolute inset-0 -m-2" />
          <div className="w-4 h-4 rounded-full border border-white bg-cyan-500 shadow-[0_0_12px_rgba(6,182,212,1)]" />
          {p.label && (
            <span className="absolute left-6 top-1/2 -translate-y-1/2 px-1.5 py-0.5 text-[10px] font-semibold text-cyan-200 bg-neutral-950/80 rounded border border-cyan-500/30 whitespace-nowrap">
              {p.label}
            </span>
          )}
        </div>
      ))}

      {/* Numbered badge markers */}
      {somBadges?.map((badge) => {
        const x = Math.max(10, Math.min(window.innerWidth - 30, badge.center_x));
        const y = Math.max(10, Math.min(window.innerHeight - 30, badge.center_y));

        return (
          <div
            key={`badge-${badge.number}`}
            style={{
              left: `${x}px`,
              top: `${y}px`,
              transform: 'translate(-50%, -50%)',
            }}
            className="absolute flex items-center justify-center min-w-[24px] h-[24px] px-1 rounded-md bg-amber-400 text-neutral-950 font-black text-xs shadow-lg border border-neutral-950/80 animate-in zoom-in-75 duration-100"
            title={`${badge.name} (#${badge.number})`}
          >
            {badge.number}
          </div>
        );
      })}
    </div>
  );
};
