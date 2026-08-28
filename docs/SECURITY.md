# DEX — Security & Privacy Architecture

> **Specification**: Revision 4.0 (Authoritative Release)  
> **Core Principle**: Local-First, Zero-Secret-Leakage, Strict Egress Boundary  

---

## 1. PrivacyGate & DataEgressPolicy Interception Pipeline

Dex protects user data by verifying permissions before any hardware signal is captured and enforcing outbound payload validation at the last network boundary.

```mermaid
flowchart TD
    subgraph SignalCaptureGate ["1. Inbound Signal Capture Gate (PrivacyGate)"]
        Req["Signal Request (Audio / Screen / Files)"] --> CheckGate{"PrivacyGate Permission Granted?"}
        CheckGate -->|Blocked by User Policy| DropSignal["Signal Blocked & Warning Logged"]
        CheckGate -->|Allowed| Capture["Capture Signal via Native API"]
    end

    subgraph OutboundEgressGate ["2. Outbound Egress Boundary (DataEgressPolicy)"]
        Payload["Outbound Payload (LLM Request / Web Fetch)"] --> ModeCheck{"Is Local-Only Mode Active?"}
        ModeCheck -->|Yes: Local-Only| BlockCloud["Block Request: Cloud Egress Prohibited"]
        ModeCheck -->|No: Cloud Permitted| DestinationCheck{"Is Destination Localhost or Trusted Cloud?"}
        DestinationCheck -->|Untrusted Endpoint| BlockCloud
        DestinationCheck -->|Trusted Endpoint| Redactor["SecretRedactor Engine"]
        
        Redactor --> ScanSecrets{"Contains API Key / Token Pattern?"}
        ScanSecrets -->|Secret Detected| BlockSecret["Block Request: Sensitive Token Detected"]
        ScanSecrets -->|Clean Payload| TransmitOutbound["Transmit Over Encrypted HTTPS Channel"]
    end
```

---

## 2. Redacted Credential Patterns (`SecretRedactor`)

The `SecretRedactor` scans all outbound payloads against high-signal regex patterns:
- OpenAI API Keys (`sk-...`)
- Anthropic API Keys (`sk-ant-...`)
- GitHub Personal Access Tokens (`ghp_...`, `gho_...`)
- Google Cloud API Keys (`AIza...`)
- AWS Access Keys (`AKIA...`)
- Slack Tokens (`xoxb-...`, `xoxp-...`)
- Private RSA/EC Key Headers (`-----BEGIN PRIVATE KEY-----`)
- Bearer Tokens
