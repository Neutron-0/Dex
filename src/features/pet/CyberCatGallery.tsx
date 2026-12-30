import React from 'react';
import { Cat } from 'lucide-react';
import { CYBERCAT_GALLERY } from './cyberCatAssets';
import { useThemeStore } from '../../stores/themeStore';

export const CyberCatGallery: React.FC = () => {
  const reducedMotion = useThemeStore((s) => s.reducedMotion);

  return (
    <div className="p-4 rounded-[var(--radius-lg)] bg-[var(--bg-surface)] border border-[var(--border-subtle)] space-y-3">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-[13px] font-semibold text-[var(--text-primary)]">
          <Cat className="w-4 h-4 text-[var(--accent)]" />
          <span>Cyber Cat expressions ({CYBERCAT_GALLERY.length} clips)</span>
        </div>
        {reducedMotion && (
          <span className="text-xs text-[var(--text-muted)]">Reduced motion active</span>
        )}
      </div>
      <p className="text-xs text-[var(--text-secondary)] leading-relaxed">
        Dex plays these expressions on the desktop companion based on real assistant states—listening, thinking, working, celebrating, or resting.
      </p>
      <div className="grid grid-cols-3 sm:grid-cols-5 gap-2.5">
        {CYBERCAT_GALLERY.map((clip) => (
          <div
            key={clip.name}
            className="flex flex-col items-center text-center gap-1 p-2.5 rounded-[var(--radius-md)] bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
          >
            <img
              src={clip.src}
              alt={`Cyber Cat ${clip.name}`}
              className="w-14 h-14 object-contain"
              draggable={false}
            />
            <span className="text-xs font-medium text-[var(--text-primary)]">{clip.name}</span>
            <span className="text-[11px] leading-tight text-[var(--text-muted)]">{clip.trigger}</span>
          </div>
        ))}
      </div>
    </div>
  );
};
