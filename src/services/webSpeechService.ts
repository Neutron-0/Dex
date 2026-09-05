//! Web Speech API Service — 100% Free, Real-Time Speech Recognition
//!
//! Uses the native Chromium / WebView2 speech engine built into Windows.
//! Zero API keys, zero token costs, real-time interim results.

type TranscriptCallback = (transcript: string, isFinal: boolean) => void;
type ErrorCallback = (error: string) => void;
type StatusCallback = (listening: boolean) => void;

class WebSpeechService {
  private recognition: any = null;
  private isListening: boolean = false;
  private shouldKeepListening: boolean = false;
  private transcriptCallbacks: Set<TranscriptCallback> = new Set();
  private errorCallbacks: Set<ErrorCallback> = new Set();
  private statusCallbacks: Set<StatusCallback> = new Set();

  constructor() {
    this.initRecognition();
  }

  private initRecognition() {
    if (typeof window === 'undefined') return;

    const SpeechRecognition =
      (window as any).SpeechRecognition || (window as any).webkitSpeechRecognition;

    if (!SpeechRecognition) {
      console.warn('[WebSpeechService] SpeechRecognition not supported in this environment');
      return;
    }

    try {
      this.recognition = new SpeechRecognition();
      this.recognition.continuous = true;
      this.recognition.interimResults = true;
      this.recognition.lang = 'en-US';
      this.recognition.maxAlternatives = 1;

      this.recognition.onstart = () => {
        this.isListening = true;
        this.notifyStatus(true);
      };

      this.recognition.onresult = (event: any) => {
        let interimTranscript = '';
        let finalTranscript = '';

        for (let i = event.resultIndex; i < event.results.length; ++i) {
          const transcript = event.results[i][0].transcript;
          if (event.results[i].isFinal) {
            finalTranscript += transcript;
          } else {
            interimTranscript += transcript;
          }
        }

        if (finalTranscript.trim()) {
          this.notifyTranscript(finalTranscript.trim(), true);
        } else if (interimTranscript.trim()) {
          this.notifyTranscript(interimTranscript.trim(), false);
        }
      };

      this.recognition.onerror = (event: any) => {
        // Ignore expected silence or aborted events
        if (event.error === 'no-speech' || event.error === 'aborted') {
          return;
        }
        console.warn('[WebSpeechService] Recognition error:', event.error);
        this.notifyError(event.error);
      };

      this.recognition.onend = () => {
        this.isListening = false;
        // Auto-restart if user still intended to be listening
        if (this.shouldKeepListening) {
          try {
            this.recognition?.start();
          } catch (e) {
            this.notifyStatus(false);
          }
        } else {
          this.notifyStatus(false);
        }
      };
    } catch (e) {
      console.error('[WebSpeechService] Failed to initialize SpeechRecognition:', e);
    }
  }

  public isSupported(): boolean {
    if (typeof window === 'undefined') return false;
    return !!((window as any).SpeechRecognition || (window as any).webkitSpeechRecognition);
  }

  public startListening(): boolean {
    if (!this.recognition) {
      this.initRecognition();
    }
    if (!this.recognition) return false;

    try {
      this.shouldKeepListening = true;
      this.recognition.start();
      return true;
    } catch (e) {
      // Already running or permission issue
      this.isListening = true;
      return true;
    }
  }

  public stopListening() {
    this.shouldKeepListening = false;
    if (this.recognition && this.isListening) {
      try {
        this.recognition.stop();
      } catch (e) {
        // Ignore
      }
    }
    this.isListening = false;
    this.notifyStatus(false);
  }

  public onTranscript(cb: TranscriptCallback): () => void {
    this.transcriptCallbacks.add(cb);
    return () => this.transcriptCallbacks.delete(cb);
  }

  public onError(cb: ErrorCallback): () => void {
    this.errorCallbacks.add(cb);
    return () => this.errorCallbacks.delete(cb);
  }

  public onStatus(cb: StatusCallback): () => void {
    this.statusCallbacks.add(cb);
    return () => this.statusCallbacks.delete(cb);
  }

  private notifyTranscript(text: string, isFinal: boolean) {
    this.transcriptCallbacks.forEach((cb) => cb(text, isFinal));
  }

  private notifyError(err: string) {
    this.errorCallbacks.forEach((cb) => cb(err));
  }

  private notifyStatus(active: boolean) {
    this.statusCallbacks.forEach((cb) => cb(active));
  }
}

export const webSpeechService = new WebSpeechService();
