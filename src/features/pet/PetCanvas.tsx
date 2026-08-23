// Living Pet Presence Component — Canvas Vector Wisp Renderer

import React, { useEffect, useRef } from 'react';
import { usePetStore } from '../../stores/petStore';

interface PetCanvasProps {
  size?: number;
  className?: string;
  interactive?: boolean;
}

export const PetCanvas: React.FC<PetCanvasProps> = ({
  size = 140,
  className = '',
  interactive = true,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const { mood, interact } = usePetStore();

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let animFrameId: number;
    let startTime = performance.now();

    const render = (now: number) => {
      const elapsed = (now - startTime) / 1000;
      ctx.clearRect(0, 0, size, size);

      const center = size / 2;
      const scale = size / 100;

      // Bobbing oscillator
      const bobFreq = mood === 'working' ? 4 : mood === 'thinking' ? 2 : 1.5;
      const bobAmp = mood === 'working' ? 4 : 2.5;
      const bob = Math.sin(elapsed * bobFreq) * bobAmp;
      const breathe = Math.sin(elapsed * 2) * 1.5;

      // 1. Soft Outer Halo / Translucent Glow
      const glowGrad = ctx.createRadialGradient(center, center + bob, 15 * scale, center, center + bob, 45 * scale);
      if (mood === 'error') {
        glowGrad.addColorStop(0, 'rgba(239, 68, 68, 0.45)');
        glowGrad.addColorStop(1, 'rgba(239, 68, 68, 0)');
      } else if (mood === 'working') {
        glowGrad.addColorStop(0, 'rgba(168, 85, 247, 0.55)');
        glowGrad.addColorStop(1, 'rgba(168, 85, 247, 0)');
      } else if (mood === 'happy') {
        glowGrad.addColorStop(0, 'rgba(236, 72, 153, 0.5)');
        glowGrad.addColorStop(1, 'rgba(236, 72, 153, 0)');
      } else {
        glowGrad.addColorStop(0, 'rgba(147, 51, 234, 0.35)');
        glowGrad.addColorStop(1, 'rgba(147, 51, 234, 0)');
      }
      ctx.fillStyle = glowGrad;
      ctx.beginPath();
      ctx.arc(center, center + bob, 45 * scale, 0, Math.PI * 2);
      ctx.fill();

      // 2. Flame / Teardrop Silhouette Body
      ctx.save();
      ctx.translate(center, center + bob);

      ctx.beginPath();
      ctx.moveTo(0, -28 * scale - breathe);
      // Right curve
      ctx.bezierCurveTo(24 * scale + breathe, -10 * scale, 26 * scale, 24 * scale, 0, 30 * scale);
      // Left curve
      ctx.bezierCurveTo(-26 * scale, 24 * scale, -24 * scale - breathe, -10 * scale, 0, -28 * scale - breathe);
      ctx.closePath();

      const bodyGrad = ctx.createLinearGradient(0, -30 * scale, 0, 30 * scale);
      if (mood === 'error') {
        bodyGrad.addColorStop(0, '#f87171');
        bodyGrad.addColorStop(0.5, '#dc2626');
        bodyGrad.addColorStop(1, '#450a0a');
      } else {
        bodyGrad.addColorStop(0, '#c084fc');
        bodyGrad.addColorStop(0.4, '#9333ea');
        bodyGrad.addColorStop(1, '#1e1035');
      }
      ctx.fillStyle = bodyGrad;
      ctx.fill();

      // 3. Near-black violet Shadow Core (Face Zone)
      ctx.beginPath();
      ctx.ellipse(0, 4 * scale, 14 * scale, 12 * scale, 0, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(15, 7, 30, 0.85)';
      ctx.fill();

      // 4. Glowing Eyes
      const blink = Math.sin(elapsed * 0.8) > 0.96;
      ctx.fillStyle = '#faf5ff';
      ctx.shadowColor = '#d8b4fe';
      ctx.shadowBlur = 8;

      if (blink || mood === 'sleeping') {
        // Closed / sleepy eyes
        ctx.strokeStyle = '#e9d5ff';
        ctx.lineWidth = 2 * scale;
        ctx.beginPath();
        ctx.arc(-6 * scale, 3 * scale, 3 * scale, 0.1 * Math.PI, 0.9 * Math.PI);
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(6 * scale, 3 * scale, 3 * scale, 0.1 * Math.PI, 0.9 * Math.PI);
        ctx.stroke();
      } else if (mood === 'happy') {
        // Joyful arch eyes
        ctx.strokeStyle = '#ffffff';
        ctx.lineWidth = 2.5 * scale;
        ctx.beginPath();
        ctx.arc(-6 * scale, 4 * scale, 4 * scale, 1.1 * Math.PI, 1.9 * Math.PI);
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(6 * scale, 4 * scale, 4 * scale, 1.1 * Math.PI, 1.9 * Math.PI);
        ctx.stroke();
      } else {
        // Normal glowing oval eyes
        ctx.beginPath();
        ctx.ellipse(-6 * scale, 2 * scale, 2.8 * scale, 3.8 * scale, 0, 0, Math.PI * 2);
        ctx.ellipse(6 * scale, 2 * scale, 2.8 * scale, 3.8 * scale, 0, 0, Math.PI * 2);
        ctx.fill();

        // Eye highlights
        ctx.fillStyle = '#ffffff';
        ctx.beginPath();
        ctx.arc(-5 * scale, 0.5 * scale, 1 * scale, 0, Math.PI * 2);
        ctx.arc(7 * scale, 0.5 * scale, 1 * scale, 0, Math.PI * 2);
        ctx.fill();
      }

      ctx.restore();
      animFrameId = requestAnimationFrame(render);
    };

    animFrameId = requestAnimationFrame(render);
    return () => cancelAnimationFrame(animFrameId);
  }, [size, mood]);

  return (
    <div
      onClick={interactive ? interact : undefined}
      className={`relative inline-flex items-center justify-center cursor-pointer transition-transform duration-200 hover:scale-105 active:scale-95 select-none ${className}`}
      title={`Dex (${mood})`}
    >
      <canvas ref={canvasRef} width={size} height={size} className="drop-shadow-lg" />
    </div>
  );
};
