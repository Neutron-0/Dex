// Cyber Cat animation pack gallery — every GIF from the supplied artwork
// folder, displayed with the assistant state that triggers it. Lives at the
// bottom of Settings so the full character set is visible in-app.

import React from 'react';
import { Cat } from 'lucide-react';
import { CYBERCAT_GALLERY } from './cyberCatAssets';

export const CyberCatGallery: React.FC = () => {
  return (
    <div className="p-4 rounded-2xl bg-[#141522] border border-[#24263a] space-y-3">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2 text-xs font-semibold text-gray-200">
          <Cat className="w-4 h-4 text-orange-400" />
          <span>Cyber Cat animation pack ({CYBERCAT_GALLERY.length} clips)</span>
        </div>
        <span className="text-[10px] text-gray-500">Supplied artwork — blue accents tweaked to orange</span>
      </div>
      <p className="text-[11px] text-gray-400">
        Dex plays these clips on the desktop pet (and the mini variants in the sidebar). Each clip is tied to a
        real assistant state — try clicking, dragging, or poking the cat, then running a multi-step task.
      </p>
      <div className="grid grid-cols-3 sm:grid-cols-5 gap-2.5">
        {CYBERCAT_GALLERY.map((clip) => (
          <div key={clip.name} className="flex flex-col items-center text-center gap-1 p-2 rounded-xl bg-[#1a1b2b] border border-[#2c2f48]">
            <img src={clip.src} alt={`Cyber Cat ${clip.name}`} className="w-16 h-16 object-contain" draggable={false} />
            <span className="text-[10px] font-semibold text-gray-200">{clip.name}</span>
            <span className="text-[9px] leading-tight text-gray-500">{clip.trigger}</span>
          </div>
        ))}
      </div>
    </div>
  );
};
