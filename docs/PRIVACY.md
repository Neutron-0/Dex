# DEX — PrivacyGate & Onboarding Specifications

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Subsystems**: `src-tauri/src/privacy/`, `src-tauri/src/onboarding/`  

---

## 1. Capability Permission Decision Matrix

```mermaid
flowchart TD
    InboundReq["Hardware / Data Signal Requested"] --> CheckPolicy{"PrivacyPolicy Rule Evaluation"}

    CheckPolicy -->|Audio Capture| AudioPerm{"allow_audio_capture == true?"}
    AudioPerm -->|No| BlockSignal["Signal Dropped (Permission Denied)"]
    AudioPerm -->|Yes| AllowSignal["Signal Passed to Pipeline"]

    CheckPolicy -->|Screen Capture| ScreenPerm{"allow_screen_capture == true?"}
    ScreenPerm -->|No| BlockSignal
    ScreenPerm -->|Yes| AllowSignal

    CheckPolicy -->|Window Inspection| WindowPerm{"allow_window_title_inspection == true?"}
    WindowPerm -->|No| RedactTitle["Redact Window Title to '[Protected Window]'"]
    WindowPerm -->|Yes| AllowSignal

    CheckPolicy -->|Outbound Network| NetworkPerm{"allow_cloud_egress == true?"}
    NetworkPerm -->|No / Local-Only| BlockNetwork["Outbound Network Request Blocked"]
    NetworkPerm -->|Yes| SecretScan["Pass to SecretRedactor"]
```
