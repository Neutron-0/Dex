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

const TRUSTED_TOKEN = '6A5AA1D4EAFF4E9FB37E23D68491D6F4';
const EDGE_WS_BASE = 'wss://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1';

class TTSService {
  private currentVoice: string = 'en-US-ChristopherNeural';
  private audioContext: AudioContext | null = null;
  private currentSource: AudioBufferSourceNode | null = null;
  private isSpeaking: boolean = false;
  private onSpeakingChangeCallbacks: ((speaking: boolean) => void)[] = [];
  private onAmplitudeCallbacks: ((amplitude: number) => void)[] = [];
  private animationFrameId: number | null = null;
  private cachedVoices: SpeechSynthesisVoice[] = [];

  constructor() {
    if (typeof window !== 'undefined') {
      const savedVoice = localStorage.getItem('dex_neural_voice');
      if (savedVoice) {
        this.currentVoice = savedVoice;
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
    if (isTauri()) {
      void safeInvoke('stop_native_tts');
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

  public async speak(text: string, customVoice?: string): Promise<void> {
    const cleanText = text.trim();
    if (!cleanText) return;

    // Immediately stop any active speech (Barge-In)
    this.stop();

    const voice = customVoice || this.currentVoice;

    if (isTauri()) {
      this.setSpeakingState(true);
      try {
        await safeInvoke('speak_native_tts', { text: cleanText, voice });
      } catch (err) {
        console.warn('Native Windows TTS failed, falling back to Web Speech:', err);
        this.fallbackWebSpeech(cleanText, voice);
      } finally {
        this.setSpeakingState(false);
      }
      return;
    }

    try {
      const { usePrivacyStore } = await import('../stores/privacyStore');
      const policy = usePrivacyStore.getState().policy;
      if (policy.local_only_mode || !policy.allow_cloud_egress) {
        this.fallbackWebSpeech(cleanText, voice);
        return;
      }
      const audioBuffer = await this.synthesizeEdgeNeural(cleanText, voice);
      await this.playAudioBuffer(audioBuffer);
    } catch {
      this.fallbackWebSpeech(cleanText, voice);
    }
  }

  private synthesizeEdgeNeural(text: string, voiceName: string): Promise<ArrayBuffer> {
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
          `<prosody pitch='+0Hz' rate='+0%' volume='+0%'>${escaped}</prosody>` +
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
        reject(err);
      };

      ws.onclose = () => {
        clearTimeout(timeout);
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

  private async playAudioBuffer(arrayBuffer: ArrayBuffer): Promise<void> {
    if (!this.audioContext || this.audioContext.state === 'closed') {
      const AudioCtx = window.AudioContext || (window as any).webkitAudioContext;
      this.audioContext = new AudioCtx();
    }

    if (this.audioContext.state === 'suspended') {
      await this.audioContext.resume();
    }

    const decoded = await this.audioContext.decodeAudioData(arrayBuffer);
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
        this.setSpeakingState(false);
        this.currentSource = null;
        resolve();
      };
      source.start(0);
    });
  }

  private startAmplitudeLoop(analyser: AnalyserNode) {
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

  private fallbackWebSpeech(text: string, requestedVoiceId?: string) {
    if (typeof window === 'undefined' || !('speechSynthesis' in window)) {
      return;
    }
    this.setSpeakingState(true);
    const utterance = new SpeechSynthesisUtterance(text);
    const targetVoiceId = requestedVoiceId || this.currentVoice;
    const profile = VOICE_PROFILES[targetVoiceId] || VOICE_PROFILES['en-US-ChristopherNeural'];

    utterance.pitch = profile.pitch;
    utterance.rate = profile.rate;

    const voices = this.cachedVoices.length > 0 ? this.cachedVoices : window.speechSynthesis.getVoices();
    if (voices && voices.length > 0) {
      // 1. Try matching by preferred name patterns (e.g. 'david', 'zira', 'hazel', etc.)
      let matchedVoice = voices.find((v) => {
        const nameLower = v.name.toLowerCase();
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
      this.setSpeakingState(false);
    };
    utterance.onerror = () => {
      this.setSpeakingState(false);
    };

    window.speechSynthesis.speak(utterance);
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
