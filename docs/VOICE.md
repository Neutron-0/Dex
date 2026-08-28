# DEX — Voice Foundation & Smart Dictation

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Audio Backend**: WASAPI (Low-Latency Stream Capture)  
> **ASR Engines**: Vosk (Offline Local) & Whisper GGML  
> **Text Injection**: Instant Clipboard Injection + Win32 Fallback  

---

## 1. End-to-End Audio & Transcription Pipeline

```mermaid
flowchart TD
    subgraph AudioCapture ["1. WASAPI Audio Capture & Resampling"]
        Mic["Microphone Input (WASAPI 48kHz)"] --> Buffer["Ring Buffer (50ms chunks)"]
        Buffer --> Resampler["Stream Resampler (48kHz -> 16kHz Mono i16)"]
    end

    subgraph VADSubsystem ["2. Voice Activity Detection (VAD)"]
        Resampler --> EnergyVAD["RMS Energy Detector (Threshold: -45 dB)"]
        EnergyVAD --> SilenceHangover["Silence Hangover Buffer (600ms grace)"]
        SilenceHangover --> Segmenter["Audio Frame Segmenter"]
    end

    subgraph ASREngine ["3. Offline Speech Recognition Engine"]
        Segmenter --> VoskEngine["Vosk ASR Engine (vosk-model-small-en-us)"]
        VoskEngine --> RawTranscript["Raw Speech Transcript"]
    end

    subgraph SmartFormatter ["4. Smart Dictation & Rule Engine"]
        RawTranscript --> FillerRemoval["Filler Word Stripper ('um', 'uh', 'like')"]
        FillerRemoval --> Punctuation["Spoken Punctuation Formatter (period, comma, newline)"]
        Punctuation --> Backtracking["Inline Backtracking Processor ('scratch that', 'correction')"]
        Backtracking --> CasingEngine["AppStyleMapping Casing (camelCase, snake_case)"]
    end

    subgraph TextInjection ["5. Native Text Injection Subsystem"]
        CasingEngine --> Injector{"TextInjector Mode"}
        Injector -->|Paste Mode: Default| ClipboardPaste["Clipboard Injection (arboard + Win32 Ctrl+V)"]
        Injector -->|Type Mode: Keystrokes| SendInput["Win32 SendInput (Unicode Keystrokes)"]
        ClipboardPaste --> ActiveApp["Active Target Window (VS Code, Chrome, Word)"]
        SendInput --> ActiveApp
    end
```

---

## 2. Smart Dictation Formatting Rules & Backtracking

```mermaid
stateDiagram-v2
    [*] --> RawInput

    RawInput --> FillerStripping : Strip "um", "uh", "you know"
    FillerStripping --> PunctuationTranslation : "comma" -> ",", "period" -> "."

    state PunctuationTranslation {
        [*] --> CheckPunctuation
        CheckPunctuation --> TranslatePeriod : "new paragraph" -> "

"
        CheckPunctuation --> TranslateComma : "colon" -> ":"
    }

    PunctuationTranslation --> BacktrackingCheck : Contains "scratch that"?

    state BacktrackingCheck {
        [*] --> EvaluateBacktrack
        EvaluateBacktrack --> RemoveLastSentence : "scratch that" at end
        EvaluateBacktrack --> ReplaceInline : "correction [X]" replaced
    }

    BacktrackingCheck --> CasingApplication : Apply Active Context Casing

    state CasingApplication {
        [*] --> CheckActiveApp
        CheckActiveApp --> CamelCase : VS Code (.ts / .js)
        CheckActiveApp --> SnakeCase : Rust (.rs) / Python (.py)
        CheckActiveApp --> SentenceCase : Default / Word / Chrome
    }

    CasingApplication --> [*] : Formatted Text Ready for Injection
```
