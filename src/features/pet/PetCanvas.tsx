// Living Pet Presence Component — Canvas Vector Wisp Renderer
// Full support for 5 living animation states: Idle, Listening Wave, Thinking Orbit, Speaking Mouth Sync, Celebration Bounce.

import React, { useEffect, useRef, useState } from 'react';
import { usePetStore } from '../../stores/petStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { useExecutionStore } from '../../stores/executionStore';
import { ttsService } from '../../services/ttsService';
import { dismissPetBootSurface } from '../widget/petBootSurface';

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
  const { state: voiceState, audioLevel } = useVoiceStore();
  const execStatus = useExecutionStore((s) => s.status);
  const [ttsAmplitude, setTtsAmplitude] = useState<number>(0);
  const [isSpeakingTts, setIsSpeakingTts] = useState<boolean>(false);

  useEffect(() => {
    const unsubAmp = ttsService.onAmplitude((amp) => {
      setTtsAmplitude(amp);
    });
    const unsubSpeak = ttsService.onSpeakingChange((speaking) => {
      setIsSpeakingTts(speaking);
    });
    return () => {
      unsubAmp();
      unsubSpeak();
    };
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let animFrameId: number;
    const startTime = performance.now();
    // The static stand-in in index.html stays up until the real pet has
    // actually painted one frame, so the window never goes blank in between.
    let bootSurfaceDismissed = false;

    const render = (now: number) => {
      const elapsed = (now - startTime) / 1000;
      ctx.clearRect(0, 0, size, size);

      const center = size / 2;
      const scale = size / 100;

      const isListening = voiceState === 'listening';
      const isWaitingApproval = execStatus === 'waiting_approval';
      const isRecovering = execStatus === 'recovering';
      const isError = mood === 'error' || execStatus === 'failed';
      const isThinking =
        voiceState === 'routing' ||
        voiceState === 'transcribing' ||
        execStatus === 'planning' ||
        execStatus === 'verifying' ||
        mood === 'thinking';
      const isSpeaking = isSpeakingTts || mood === 'working' || execStatus === 'executing';
      const isCelebration = mood === 'happy' || execStatus === 'completed';

      // 1. Dynamic Bobbing Oscillator
      const bobFreq = isThinking ? 3.0 : isListening ? 2.5 : isCelebration ? 4.5 : 1.6;
      const bobAmp = isCelebration ? 5.0 : isListening ? 3.0 : 2.0;
      const bob = Math.sin(elapsed * bobFreq) * bobAmp;
      const breathe = Math.sin(elapsed * 2) * 1.5;

      // 2. Listening Waveform Ring or Thinking Orbital Sparks
      if (isListening) {
        // Pulsing cyan acoustic halo
        const pulse = Math.abs(Math.sin(elapsed * 4)) * 6 * scale + (audioLevel * 12 * scale);
        ctx.save();
        ctx.beginPath();
        ctx.arc(center, center + bob, (38 * scale) + pulse, 0, Math.PI * 2);
        ctx.strokeStyle = `rgba(6, 182, 212, ${0.4 + Math.min(0.5, audioLevel * 2)})`;
        ctx.lineWidth = 2 * scale;
        ctx.setLineDash([4 * scale, 3 * scale]);
        ctx.stroke();
        ctx.restore();
      } else if (isThinking) {
        // Orbiting glowing plasma particles
        ctx.save();
        for (let i = 0; i < 3; i++) {
          const angle = elapsed * 3 + (i * (Math.PI * 2 / 3));
          const orbitR = 34 * scale;
          const ox = center + Math.cos(angle) * orbitR;
          const oy = (center + bob) + Math.sin(angle) * (orbitR * 0.45);
          ctx.beginPath();
          ctx.arc(ox, oy, 2.5 * scale, 0, Math.PI * 2);
          ctx.fillStyle = '#a855f7';
          ctx.shadowColor = '#c084fc';
          ctx.shadowBlur = 8;
          ctx.fill();
        }
        ctx.restore();
      }

      // 3. Soft Ambient Outer Glow
      const glowGrad = ctx.createRadialGradient(center, center + bob, 12 * scale, center, center + bob, 46 * scale);
      if (isError) {
        glowGrad.addColorStop(0, 'rgba(239, 68, 68, 0.45)');
        glowGrad.addColorStop(1, 'rgba(239, 68, 68, 0)');
      } else if (isWaitingApproval || isRecovering) {
        glowGrad.addColorStop(0, 'rgba(245, 158, 11, 0.5)');
        glowGrad.addColorStop(1, 'rgba(245, 158, 11, 0)');
      } else if (isListening) {
        glowGrad.addColorStop(0, 'rgba(6, 182, 212, 0.5)');
        glowGrad.addColorStop(1, 'rgba(6, 182, 212, 0)');
      } else if (isCelebration) {
        glowGrad.addColorStop(0, 'rgba(236, 72, 153, 0.55)');
        glowGrad.addColorStop(1, 'rgba(236, 72, 153, 0)');
      } else {
        glowGrad.addColorStop(0, 'rgba(147, 51, 234, 0.4)');
        glowGrad.addColorStop(1, 'rgba(147, 51, 234, 0)');
      }
      ctx.fillStyle = glowGrad;
      ctx.beginPath();
      ctx.arc(center, center + bob, 46 * scale, 0, Math.PI * 2);
      ctx.fill();

      // 4. Mascot Silhouette Body
      ctx.save();
      ctx.translate(center, center + bob);

      ctx.beginPath();
      ctx.moveTo(0, -28 * scale - breathe);
      ctx.bezierCurveTo(24 * scale + breathe, -10 * scale, 26 * scale, 24 * scale, 0, 30 * scale);
      ctx.bezierCurveTo(-26 * scale, 24 * scale, -24 * scale - breathe, -10 * scale, 0, -28 * scale - breathe);
      ctx.closePath();

      const bodyGrad = ctx.createLinearGradient(0, -30 * scale, 0, 30 * scale);
      if (isError) {
        bodyGrad.addColorStop(0, '#f87171');
        bodyGrad.addColorStop(0.5, '#dc2626');
        bodyGrad.addColorStop(1, '#450a0a');
      } else if (isWaitingApproval || isRecovering) {
        bodyGrad.addColorStop(0, '#fcd34d');
        bodyGrad.addColorStop(0.45, '#d97706');
        bodyGrad.addColorStop(1, '#451a03');
      } else if (isListening) {
        bodyGrad.addColorStop(0, '#67e8f9');
        bodyGrad.addColorStop(0.4, '#0891b2');
        bodyGrad.addColorStop(1, '#0e2a38');
      } else {
        bodyGrad.addColorStop(0, '#c084fc');
        bodyGrad.addColorStop(0.4, '#9333ea');
        bodyGrad.addColorStop(1, '#1e1035');
      }
      ctx.fillStyle = bodyGrad;
      ctx.fill();

      // 5. Face Zone
      ctx.beginPath();
      ctx.ellipse(0, 4 * scale, 14 * scale, 12 * scale, 0, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(15, 7, 30, 0.88)';
      ctx.fill();

      // 6. Glowing Eyes
      const blink = Math.sin(elapsed * 0.8) > 0.96;
      ctx.fillStyle = '#faf5ff';
      ctx.shadowColor = '#d8b4fe';
      ctx.shadowBlur = 8;

      if (blink || mood === 'sleeping') {
        ctx.strokeStyle = '#e9d5ff';
        ctx.lineWidth = 2 * scale;
        ctx.beginPath();
        ctx.arc(-6 * scale, 3 * scale, 3 * scale, 0.1 * Math.PI, 0.9 * Math.PI);
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(6 * scale, 3 * scale, 3 * scale, 0.1 * Math.PI, 0.9 * Math.PI);
        ctx.stroke();
      } else if (isCelebration) {
        ctx.strokeStyle = '#ffffff';
        ctx.lineWidth = 2.5 * scale;
        ctx.beginPath();
        ctx.arc(-6 * scale, 4 * scale, 4 * scale, 1.1 * Math.PI, 1.9 * Math.PI);
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(6 * scale, 4 * scale, 4 * scale, 1.1 * Math.PI, 1.9 * Math.PI);
        ctx.stroke();
      } else {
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

      // 7. Speaking Mouth Sync
      if (isSpeaking) {
        const mouthOpen = Math.max(1.5, ttsAmplitude * 7 * scale);
        ctx.beginPath();
        ctx.ellipse(0, 9 * scale, 3.5 * scale, mouthOpen, 0, 0, Math.PI * 2);
        ctx.fillStyle = '#f472b6';
        ctx.shadowBlur = 0;
        ctx.fill();
      }

      ctx.restore();
      animFrameId = requestAnimationFrame(render);

      if (!bootSurfaceDismissed) {
        bootSurfaceDismissed = true;
        dismissPetBootSurface();
      }
    };

    animFrameId = requestAnimationFrame(render);
    return () => cancelAnimationFrame(animFrameId);
  }, [size, mood, voiceState, execStatus, audioLevel, ttsAmplitude, isSpeakingTts]);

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
