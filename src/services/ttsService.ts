// Zero-Subscription Studio Human Neural Voice Engine
// Connects to native Windows voices (Hazel, David, Zira) or Edge/OpenAI Neural TTS.
// Zero paid API keys required. Real SAPI/OneCore voice modulation and instant barge-in.

import { safeInvoke, isTauri } from './tauriBridge';

export interface TTSVoiceOption {
  id: string;
  name: string;
  gender: 'male' | 'female';
  accent: string;
  description: string;
}

export interface VoiceProfile {
  nameMatch: string[];
  gender: 'male' | 'female';
  lang: string;
  pitch: number;
  rate: number;
}

export const VOICE_PROFILES: Record<string, VoiceProfile> = {
  'en-US-ChristopherNeural': {
    nameMatch: ['christopher', 'david', 'mark', 'male'],
    gender: 'male',
    lang: 'en-US',
    pitch: 0.80, // Deep, commanding, Jarvis-like butler
    rate: 0.94,
  },
  'en-US-JennyNeural': {
    nameMatch: ['jenny', 'zira', 'susan', 'catherine', 'female'],
    gender: 'female',
    lang: 'en-US',
    pitch: 1.10, // Warm, friendly, natural female companion
    rate: 1.02,
  },
  'en-US-GuyNeural': {
    nameMatch: ['guy', 'david', 'mark', 'male'],
    gender: 'male',
    lang: 'en-US',
    pitch: 1.08, // Upbeat, energetic casual male tone
    rate: 1.14,
  },
  'en-US-AriaNeural': {
    nameMatch: ['aria', 'zira', 'susan', 'female'],
    gender: 'female',
    lang: 'en-US',
    pitch: 1.28, // Bright, expressive, animated assistant
    rate: 1.06,
  },
  'en-GB-RyanNeural': {
    nameMatch: ['george', 'ryan', 'david', 'male'],
    gender: 'male',
    lang: 'en-GB',
    pitch: 0.88, // Crisp, polite British gentleman
    rate: 0.96,
  },
  'en-GB-SoniaNeural': {
    nameMatch: ['hazel', 'sonia', 'susan', 'female'],
    gender: 'female',
    lang: 'en-GB',
    pitch: 1.08, // Polished, elegant British lady tone
    rate: 1.00,
  },
};

export const NEURAL_VOICES: TTSVoiceOption[] = [
  {
    id: 'en-US-ChristopherNeural',
    name: 'Christopher (Jarvis / Butler)',
    gender: 'male',
    accent: 'US English',
    description: 'Deep, warm, sophisticated assistant voice.',
  },
  {
    id: 'en-US-JennyNeural',
    name: 'Jenny (Natural Companion)',
    gender: 'female',
    accent: 'US English',
    description: 'Warm, clear, and natural conversational voice.',
  },
  {
    id: 'en-US-GuyNeural',
    name: 'Guy (Casual Male)',
    gender: 'male',
    accent: 'US English',
    description: 'Friendly, modern male tone.',
  },
  {
    id: 'en-US-AriaNeural',
    name: 'Aria (Expressive)',
    gender: 'female',
    accent: 'US English',
    description: 'Expressive and engaging assistant.',
  },
  {
    id: 'en-GB-RyanNeural',
    name: 'Ryan (British Butler)',
    gender: 'male',
    accent: 'British English',
    description: 'Crisp British gentleman tone.',
  },
  {
    id: 'en-GB-SoniaNeural',
    name: 'Sonia (British Elegance)',
    gender: 'female',
    accent: 'British English',
    description: 'Polished British conversational tone.',
  },
];

export type TtsEngine = 'auto' | 'piper' | 'edge' | 'windows';

export interface TtsStatus {
  piper_available: boolean;
  piper_path: string | null;
  piper_voices: string[];
  sapi_available: boolean;
  edge_available: boolean;
}

/** Local Piper voices (files under models/tts/voices, see scripts/setup-piper.ps1). */
export const PIPER_VOICES: TTSVoiceOption[] = [
  {
    id: 'en_US-lessac-medium',
    name: 'Lessac (US Male)',
    gender: 'male',
    accent: 'US English',
    description: 'Local neural voice. Default Piper voice.',
  },
  {
    id: 'en_US-amy-medium',
    name: 'Amy (US Female)',
    gender: 'female',
    accent: 'US English',
    description: 'Local neural voice, warm US female.',
  },
  {
    id: 'en_GB-alan-medium',
    name: 'Alan (British Male)',
    gender: 'male',
    accent: 'British English',
    description: 'Local neural voice, British male.',
  },
];

/** One consistent sentence for fair voice comparison in the audition UI. */
export const VOICE_AUDITION_TEXT =
  "Hello! I am Dex, your ambient AI desktop companion. Ready for your command — just say the word, and I'll take care of it.";

/**
 * Normalize assistant text for natural speech: strip markdown, flatten
 * whitespace/newlines (which cause robotic pauses), and guarantee terminal
 * punctuation so prosody doesn't trail off flatly.
 */
export function prepareSpeechText(text: string): string {
  let out = text
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/https?:\/\/\S+/g, '')
    .replace(/[*_`#>]/g, '')
    .replace(/[“”]/g, '"')
    .replace(/[‘’]/g, "'")
    .replace(/[—–]/g, ', ')
    .replace(/\s+/g, ' ')
    .trim();
  out = out.replace(/,+(\s*,)+/g, ',').replace(/\s+([,.!?;:])/g, '$1');
  if (out && !/[.!?…]$/.test(out)) out += '.';
  return out;
}

/**
 * True for progress/status narration that must be shown but never spoken
 * ("Processing: …", "Thinking...", "Listening...", …). Only actual assistant
 * responses reach the user's ears.
 */
export function isStatusNarration(text: string): boolean {
  const t = text.trim();
  if (!t) return false;
  if (/^(processing|thinking|listening|working|transcribing|routing|waiting|recovering|verifying|planning|executing|dictating|recording)\s*[:…]/i.test(t)) {
    return true;
  }
  // Bare short status phrases ("Thinking...", "Working on it")
  const words = t.replace(/[.]+$/, '').split(/\s+/).filter(Boolean);
  if (words.length <= 4 && /^(thinking|listening|working|processing|transcribing|routing|waiting|verifying|planning|executing|dictating|recording|recovering)\b/i.test(t)) {
    return true;
  }
  // Longer verb-initial progress clauses ("Processing your very important
  // request", "Searching for matching files"): single clause, no sentence
  // boundary, reasonably short, and a progress-like second word — this
  // keeps genuine statements ("Working from home can be productive…")
  // speakable while still catching long status narration.
  return (
    t.length <= 120 &&
    !/[.!?]\s+\S/.test(t) &&
    /^(processing|thinking|listening|working|transcribing|routing|waiting|recovering|verifying|planning|executing|dictating|recording|searching|analyzing|generating|fetching|checking|loading|downloading)\s+(on|your|the|a|an|for|to|it|now)\b/i.test(t)
  );
}

const TRUSTED_TOKEN = '6A5AA1D4EAFF4E9FB37E23D68491D6F4';
const EDGE_WS_BASE = 'wss://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1';

class TTSService {
  private currentVoice: string = 'en-US-ChristopherNeural';
  private currentEngine: TtsEngine = 'auto';
  private currentRate: number = 1.0;
  private audioContext: AudioContext | null = null;
  private currentSource: AudioBufferSourceNode | null = null;
  private isSpeaking: boolean = false;
  private onSpeakingChangeCallbacks: ((speaking: boolean) => void)[] = [];
  private onAmplitudeCallbacks: ((amplitude: number) => void)[] = [];
  private animationFrameId: number | null = null;
  private cachedVoices: SpeechSynthesisVoice[] = [];
  // Monotonic token: every speak()/stop() bumps it; async stages (Edge
  // synth, decode, native invoke) check it after each await so a stale
  // utterance can never play over, or clear the state of, a newer one.
  private speechGeneration = 0;
  private activeSynthSocket: WebSocket | null = null;

  constructor() {
    if (typeof window !== 'undefined') {
      const savedVoice = localStorage.getItem('dex_neural_voice');
      if (savedVoice) {
        this.currentVoice = savedVoice;
      }
      const savedEngine = localStorage.getItem('dex_tts_engine');
      if (savedEngine === 'auto' || savedEngine === 'piper' || savedEngine === 'edge' || savedEngine === 'windows') {
        this.currentEngine = savedEngine;
      }
      const savedRate = Number(localStorage.getItem('dex_tts_rate'));
      if (Number.isFinite(savedRate) && savedRate >= 0.5 && savedRate <= 1.6) {
        this.currentRate = savedRate;
      }
      if ('speechSynthesis' in window) {
        this.cachedVoices = window.speechSynthesis.getVoices();
        window.speechSynthesis.onvoiceschanged = () => {
          this.cachedVoices = window.speechSynthesis.getVoices();
        };
      }
    }
  }

  public getVoice(): string {
    return this.currentVoice;
  }

  public setVoice(voiceId: string) {
    this.currentVoice = voiceId;
    if (typeof window !== 'undefined') {
      localStorage.setItem('dex_neural_voice', voiceId);
    }
  }

  public getEngine(): TtsEngine {
    return this.currentEngine;
  }

  public setEngine(engine: TtsEngine) {
    this.currentEngine = engine;
    if (typeof window !== 'undefined') {
      localStorage.setItem('dex_tts_engine', engine);
    }
  }

  public getRate(): number {
    return this.currentRate;
  }

  public setRate(rate: number) {
    const clamped = Math.min(1.6, Math.max(0.5, rate));
    this.currentRate = clamped;
    if (typeof window !== 'undefined') {
      localStorage.setItem('dex_tts_rate', String(clamped));
    }
  }

  /** Which local/cloud engines are actually available on this machine. */
  public async getStatus(): Promise<TtsStatus> {
    if (isTauri()) {
      try {
        return await safeInvoke<TtsStatus>('tts_status');
      } catch {
        // fall through to browser-safe defaults
      }
    }
    return { piper_available: false, piper_path: null, piper_voices: [], sapi_available: false, edge_available: true };
  }

  public onSpeakingChange(cb: (speaking: boolean) => void): () => void {
    this.onSpeakingChangeCallbacks.push(cb);
    return () => {
      this.onSpeakingChangeCallbacks = this.onSpeakingChangeCallbacks.filter((c) => c !== cb);
    };
  }

  public onAmplitude(cb: (amp: number) => void): () => void {
    this.onAmplitudeCallbacks.push(cb);
    return () => {
      this.onAmplitudeCallbacks = this.onAmplitudeCallbacks.filter((c) => c !== cb);
    };
  }

  public getIsSpeaking(): boolean {
    return this.isSpeaking;
  }

  private setSpeakingState(speaking: boolean) {
    this.isSpeaking = speaking;
    this.onSpeakingChangeCallbacks.forEach((cb) => cb(speaking));
    if (!speaking && this.animationFrameId) {
      cancelAnimationFrame(this.animationFrameId);
      this.animationFrameId = null;
      this.onAmplitudeCallbacks.forEach((cb) => cb(0));
    }
  }

  public stop() {
    this.speechGeneration += 1;
    if (this.activeSynthSocket && this.activeSynthSocket.readyState !== WebSocket.CLOSED) {
      try {
        this.activeSynthSocket.close();
      } catch {
        // Ignore
      }
      this.activeSynthSocket = null;
    }
    if (isTauri()) {
      void safeInvoke('stop_native_tts').catch(() => {});
    }

    if (this.currentSource) {
      try {
        this.currentSource.stop();
        this.currentSource.disconnect();
      } catch {
        // Ignore if already stopped
      }
      this.currentSource = null;
    }

    if (typeof window !== 'undefined' && 'speechSynthesis' in window) {
      try {
        window.speechSynthesis.cancel();
      } catch {
        // Ignore
      }
    }

    this.setSpeakingState(false);
  }

  /**
   * Speak text through the selected engine.
   *
   * Resolves `true` when an engine actually produced speech, `false` when
   * nothing was spoken (empty text, status narration, no available
   * engine). Callers that must not claim success on silence (e.g. the
   * voice preview) use the boolean.
   */
  public async speak(text: string, customVoice?: string, customEngine?: TtsEngine): Promise<boolean> {
    const cleanText = prepareSpeechText(text);
    if (!cleanText) return false;
    // Status narration ("Processing: …", "Thinking...") is visual only:
    // never spoken, and never interrupts a response already playing.
    if (isStatusNarration(cleanText)) return false;

    // Immediately stop any active speech (Barge-In). stop() bumps the
    // generation; capture ours for stale-checks after every await below.
    this.stop();
    const gen = ++this.speechGeneration;
    const isCurrent = () => gen === this.speechGeneration;

    const voice = customVoice || this.currentVoice;
    const engine = customEngine || this.currentEngine;
    const rate = this.currentRate;
    // An explicitly requested engine (voice audition preview) must not
    // silently substitute another engine: previewing Piper/Windows that
    // "succeeds" via cloud Edge misrepresents the selected voice, and a
    // privacy-motivated local choice must never escape to the cloud.
    // 'auto' keeps its documented fallback chain.
    const strictEngine = customEngine !== undefined && engine !== 'auto';

    // Edge Neural runs in the frontend in both browser and Tauri contexts.
    // (Previously the Tauri path forced the robotic Windows SAPI voices even
    // though natural neural voices were implemented here.)
    if (engine === 'edge') {
      if (await this.tryEdgeSynth(cleanText, voice, rate, gen)) return true;
      if (!isCurrent()) return false;
      if (strictEngine) return false;
      if (isTauri()) {
        // Privacy policy or network forbids Edge: fall back to local engines.
        return await this.speakNative(cleanText, voice, 'auto', rate, gen);
      }
      return this.fallbackWebSpeech(cleanText, voice, gen);
    }

    if (isTauri()) {
      const ok = await this.speakNative(cleanText, voice, engine, rate, gen);
      if (ok) return true;
      if (strictEngine) return false;
      if (isCurrent()) {
        if (await this.tryEdgeSynth(cleanText, voice, rate, gen)) {
          return true;
        }
        return this.fallbackWebSpeech(cleanText, voice, gen);
      }
      return false;
    }

    // Browser preview: Edge neural when egress is allowed, else Web Speech.
    if (!(await this.tryEdgeSynth(cleanText, voice, rate, gen))) {
      if (strictEngine) return false;
      return this.fallbackWebSpeech(cleanText, voice, gen);
    }
    return true;
  }

  private async speakNative(text: string, voice: string, engine: TtsEngine, rate: number, gen: number): Promise<boolean> {
    if (gen !== this.speechGeneration) return false;
    this.setSpeakingState(true);
    try {
      await safeInvoke('speak_native_tts', { text, voice, engine, rate });
      return true;
    } catch (err) {
      console.warn(`Native TTS (${engine}) failed:`, err);
      return false;
    } finally {
      // A newer utterance may be speaking now; don't clear its state.
      if (gen === this.speechGeneration) {
        this.setSpeakingState(false);
      }
    }
  }

  private async tryEdgeSynth(text: string, voice: string, rate: number, gen: number): Promise<boolean> {
    try {
      const { usePrivacyStore } = await import('../stores/privacyStore');
      const policy = usePrivacyStore.getState().policy;
      if (policy.local_only_mode || !policy.allow_cloud_egress) {
        return false;
      }
      const audioBuffer = await this.synthesizeEdgeNeural(text, voice, rate);
      // Superseded while synthesizing: report "handled" so callers don't
      // fall back to speaking the stale text, but play nothing.
      if (gen !== this.speechGeneration) return true;
      await this.playAudioBuffer(audioBuffer, gen);
      return true;
    } catch (err) {
      console.warn('Edge Neural TTS failed:', err);
      return false;
    }
  }

  private synthesizeEdgeNeural(text: string, voiceName: string, rate: number = 1.0): Promise<ArrayBuffer> {
    return new Promise((resolve, reject) => {
      const connectionId = this.generateUuid();
      const wsUrl = `${EDGE_WS_BASE}?TrustedClientToken=${TRUSTED_TOKEN}&ConnectionId=${connectionId}`;

      let ws: WebSocket | null = null;
      try {
        ws = new WebSocket(wsUrl);
      } catch (err) {
        return reject(err);
      }

      ws.binaryType = 'arraybuffer';
      this.activeSynthSocket = ws;
      const audioChunks: Uint8Array[] = [];
      const timeout = setTimeout(() => {
        if (ws && ws.readyState !== WebSocket.CLOSED) {
          ws.close();
        }
        reject(new Error('Edge TTS request timed out'));
      }, 9000);

      ws.onopen = () => {
        const timestamp = new Date().toISOString();
        // 1. Send speech config
        const configMsg =
          `Path: speech.config\r\n` +
          `X-Timestamp: ${timestamp}\r\n` +
          `Content-Type: application/json; charset=utf-8\r\n\r\n` +
          JSON.stringify({
            context: {
              synthesis: {
                audio: {
                  metadataoptions: {
                    sentenceBoundaryEnabled: 'false',
                    wordBoundaryEnabled: 'false',
                  },
                  outputFormat: 'audio-24khz-48kbitrate-mono-mp3',
                },
              },
            },
          });
        ws?.send(configMsg);

        // 2. Send SSML text
        const requestId = this.generateUuid();
        const escaped = this.escapeXml(text);
        const ssml =
          `<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='en-US'>` +
          `<voice name='${voiceName}'>` +
          `<prosody pitch='+0Hz' rate='${Math.round((rate - 1) * 100)}%' volume='+0%'>${escaped}</prosody>` +
          `</voice>` +
          `</speak>`;

        const ssmlMsg =
          `Path: ssml\r\n` +
          `X-RequestId: ${requestId}\r\n` +
          `X-Timestamp: ${timestamp}\r\n` +
          `Content-Type: application/ssml+xml\r\n\r\n` +
          ssml;
        ws?.send(ssmlMsg);
      };

      ws.onmessage = (event) => {
        if (typeof event.data === 'string') {
          if (event.data.includes('turn.end')) {
            clearTimeout(timeout);
            ws?.close();
            const fullBuffer = this.combineChunks(audioChunks);
            if (fullBuffer.byteLength > 0) {
              resolve(fullBuffer.buffer as ArrayBuffer);
            } else {
              reject(new Error('Empty audio stream received'));
            }
          }
        } else if (event.data instanceof ArrayBuffer) {
          // Binary audio packet: first 2 bytes is header length
          const view = new DataView(event.data);
          if (event.data.byteLength >= 2) {
            const headerLen = view.getUint16(0);
            if (event.data.byteLength > 2 + headerLen) {
              const audioBytes = new Uint8Array(event.data, 2 + headerLen);
              audioChunks.push(audioBytes);
            }
          }
        }
      };

      ws.onerror = (err) => {
        clearTimeout(timeout);
        if (this.activeSynthSocket === ws) this.activeSynthSocket = null;
        reject(err);
      };

      ws.onclose = () => {
        clearTimeout(timeout);
        if (this.activeSynthSocket === ws) this.activeSynthSocket = null;
        if (audioChunks.length > 0) {
          const fullBuffer = this.combineChunks(audioChunks);
          resolve(fullBuffer.buffer as ArrayBuffer);
        }
      };
    });
  }

  private combineChunks(chunks: Uint8Array[]): Uint8Array {
    const totalLen = chunks.reduce((acc, c) => acc + c.byteLength, 0);
    const result = new Uint8Array(totalLen);
    let offset = 0;
    for (const chunk of chunks) {
      result.set(chunk, offset);
      offset += chunk.byteLength;
    }
    return result;
  }

  private async playAudioBuffer(arrayBuffer: ArrayBuffer, gen: number): Promise<void> {
    if (!this.audioContext || this.audioContext.state === 'closed') {
      const AudioCtx = window.AudioContext || (window as any).webkitAudioContext;
      this.audioContext = new AudioCtx();
    }

    if (this.audioContext.state === 'suspended') {
      await this.audioContext.resume();
    }
    if (gen !== this.speechGeneration) return;

    const decoded = await this.audioContext.decodeAudioData(arrayBuffer);
    if (gen !== this.speechGeneration) return;
    const source = this.audioContext.createBufferSource();
    source.buffer = decoded;

    const analyser = this.audioContext.createAnalyser();
    analyser.fftSize = 256;
    source.connect(analyser);
    analyser.connect(this.audioContext.destination);

    this.currentSource = source;
    this.setSpeakingState(true);

    this.startAmplitudeLoop(analyser);

    return new Promise((resolve) => {
      source.onended = () => {
        // Only the current utterance may clear shared speaking state.
        if (gen === this.speechGeneration && this.currentSource === source) {
          this.setSpeakingState(false);
          this.currentSource = null;
        }
        resolve();
      };
      source.start(0);
    });
  }

  private startAmplitudeLoop(analyser: AnalyserNode) {
    // Cancel any loop from a previous utterance: stacking loops leaked
    // rAF callbacks that only stopped when they noticed isSpeaking=false.
    if (this.animationFrameId) {
      cancelAnimationFrame(this.animationFrameId);
      this.animationFrameId = null;
    }
    const dataArray = new Uint8Array(analyser.frequencyBinCount);
    const loop = () => {
      if (!this.isSpeaking) return;
      analyser.getByteFrequencyData(dataArray);
      let sum = 0;
      for (let i = 0; i < dataArray.length; i++) {
        sum += dataArray[i];
      }
      const avg = sum / dataArray.length;
      const normalized = Math.min(1.0, avg / 80.0);
      this.onAmplitudeCallbacks.forEach((cb) => cb(normalized));
      this.animationFrameId = requestAnimationFrame(loop);
    };
    this.animationFrameId = requestAnimationFrame(loop);
  }

  /**
   * Speak through the Web Speech API.
   *
   * Returns `false` when no speech was produced (stale generation, no
   * `speechSynthesis` support) so callers do not report a silent success.
   */
  private fallbackWebSpeech(text: string, requestedVoiceId?: string, gen?: number): boolean {
    if (gen !== undefined && gen !== this.speechGeneration) return false;
    if (typeof window === 'undefined' || !('speechSynthesis' in window)) {
      return false;
    }
    this.setSpeakingState(true);
    const utterance = new SpeechSynthesisUtterance(text);
    const targetVoiceId = requestedVoiceId || this.currentVoice;
    const profile = VOICE_PROFILES[targetVoiceId] || VOICE_PROFILES['en-US-ChristopherNeural'];

    utterance.pitch = profile.pitch;
    utterance.rate = profile.rate * this.currentRate;

    const voices = this.cachedVoices.length > 0 ? this.cachedVoices : window.speechSynthesis.getVoices();
    if (voices && voices.length > 0) {
      // 1. Try matching by preferred name patterns (e.g. 'david', 'zira', 'hazel', etc.)
      let matchedVoice = voices.find((v) => {
        const nameLower = v.name.toLowerCase();
        // Male profiles carry a bare 'male' pattern, which substring-
        // matches "Fe**male**" voices; never select those for them.
        if (profile.gender === 'male' && nameLower.includes('female')) {
          return false;
        }
        return profile.nameMatch.some((p) => nameLower.includes(p.toLowerCase()));
      });

      // 2. If British requested (en-GB), look specifically for UK/British voice
      if (!matchedVoice && profile.lang.includes('GB')) {
        matchedVoice = voices.find((v) => {
          const l = v.lang.toLowerCase();
          const n = v.name.toLowerCase();
          return l.includes('gb') || l.includes('uk') || n.includes('united kingdom') || n.includes('hazel') || n.includes('george');
        });
      }

      // 3. Match by gender heuristic if still not found
      if (!matchedVoice && profile.gender === 'female') {
        matchedVoice = voices.find((v) => {
          const n = v.name.toLowerCase();
          return n.includes('zira') || n.includes('hazel') || n.includes('female') || n.includes('susan') || n.includes('catherine');
        });
      }

      if (matchedVoice) {
        utterance.voice = matchedVoice;
      }
    }

    utterance.onend = () => {
      if (gen === undefined || gen === this.speechGeneration) {
        this.setSpeakingState(false);
      }
    };
    utterance.onerror = () => {
      if (gen === undefined || gen === this.speechGeneration) {
        this.setSpeakingState(false);
      }
    };

    window.speechSynthesis.speak(utterance);
    return true;
  }

  private escapeXml(unsafe: string): string {
    return unsafe.replace(/[<>&'"]/g, (c) => {
      switch (c) {
        case '<':
          return '&lt;';
        case '>':
          return '&gt;';
        case '&':
          return '&amp;';
        case '\'':
          return '&apos;';
        case '"':
          return '&quot;';
        default:
          return c;
      }
    });
  }

  private generateUuid(): string {
    return 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, function (c) {
      const r = (Math.random() * 16) | 0;
      const v = c === 'x' ? r : (r & 0x3) | 0x8;
      return v.toString(16);
    });
  }
}

export const ttsService = new TTSService();
