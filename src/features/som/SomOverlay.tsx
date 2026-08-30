//! Set-of-Mark (SOM) Numbered Badge Visual Overlay
//!
//! Overlays high-contrast numbered badges over screen interactive controls for hands-free computing.

import React from 'react';
import { useVoiceStore } from '../../stores/voiceStore';

export const SomOverlay: React.FC = () => {
  const { somBadges, clearSomBadges } = useVoiceStore();

  if (!somBadges || somBadges.length === 0) {
    return null;
  }

  return (
    <div className="fixed inset-0 pointer-events-none z-[100] select-none animate-in fade-in duration-150">
      {/* Dimmed backdrop highlight indicator */}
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

      {/* Numbered badge markers */}
      {somBadges.map((badge) => {
        // Clamp positions to viewport bounds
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
