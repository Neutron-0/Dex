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
- Dex bridge tokens (`dex_` + 32 hex characters)
- Delimiter-embedded secrets: JSON values (`{"api_key":"sk-..."}`),
  `KEY=value` assignments, URL passwords (`scheme://user:pass@host`), and
  inline `Bearer` values are detected in the raw payload, not only as
  standalone whitespace-delimited words. `read_file` output is redacted
  with the same scanner before it reaches any observation surface.

---

## 3. Local Bridge Authorization & Request Framing

The local bridge (`src-tauri/src/native/local_bridge.rs`) is the only HTTP surface
of Dex. It is bound to loopback and protected by least-privilege, per-install
tokens (`goal` scope, `read` scope).

| Rule | Enforcement |
|------|-------------|
| Every non-`/health` route needs a valid token | `Authorization: Bearer <token>` or `X-Dex-Auth: <token>`; the token is checked **per request**, never cached per connection |
| Token scope is enforced per route | A `read` token cannot POST `/api/goal`; a `goal` token cannot read the screen |
| Strict HTTP framing | Duplicate `Content-Length`, non-numeric lengths, `Transfer-Encoding` and truncated bodies are rejected before routing |
| Bounded bodies | Request bodies are capped at 512 KB (`413`), responses at 16 MB |
| Bounded screenshot capture | Captures run on `spawn_blocking`, at most 2 concurrent, at most 4M pixels |
| Bounded dry runs | At most 4 concurrent dry-run executions (`409` when exceeded) |
| Deadlines | 3 s for headers, 10 s for the full request, 15 s for writing a response |
| Slow-loris defence | Unauthenticated requests are refused as soon as the headers arrive, so a client that never sends a body cannot hold a connection permit |
| Goal endpoint validation | `/api/goal` rejects malformed goals (`400`) and oversized goals (`413`) without echoing another run's goal |
| Token lifecycle | Generation and revocation hold the store lock across the disk and memory updates; a failed delete empties the token file so it cannot be reused |

---

## 4. Workspace-Scoped Enumeration & Sensitive Path Policy

| Rule | Enforcement |
|------|-------------|
| Metadata enumeration is workspace-scoped | `list_directory`, `search_files` and `git_status` are Tier 0 inside the authorized workspace and Tier 3 (approval required) outside it |
| Bounded enumeration | `list_directory` returns at most 2 000 entries after scanning at most 50 000; `search_files` walks at most 20 000 canonicalized directories |
| Symlink/junction containment | Search roots are canonicalized before walking, so a link cannot escape the authorized workspace |
| Sensitive paths | A single `path_is_blocked` policy (raw deny list, trailing dot/space aliases, `bridge.token`/`bridge.goal.token`/`bridge.read.token`, `.env` files except templates, browser secret stores such as `Local State`, any `*.token` file, NTFS alternate data streams) guards `read_file`, `write_file`, `code_edit` and `apply_patch` |
| Canonical re-check | The resolved path is re-checked after canonicalization, so an alias cannot bypass the deny list |
| Verification checks obey the same policy | `VerificationSpec::FileExists` refuses protected paths and anything outside the authorized workspace instead of acting as a content oracle |
| App launch is allowlist-based | Only friendly aliases the launcher maps (Spotify, Chrome, VS Code, ...) are Tier 1. Any explicit path, protocol, quoted/trailing-dot form, executable extension, or unlisted program is Tier 3 — enforced identically for `launch_app`, the `computer_use` `open_app` primitive, voice "open X", and bridge `/api/app` (friendly aliases only) |
| Loopback fetch needs approval | `fetch_url` to loopback/private/link-local hosts or `.local`/`.lan`/`.internal` names is Tier 3; public URLs stay Tier 0 |
| Handle-verified file I/O | Reads/writes open the file first and verify the handle's final path against the policy-checked resolved path before transferring bytes, so a symlink swapped after the check is refused |
| Self-engineered skills never auto-run | Generation registers the skill without executing it; running it is a separate approval-gated step whose dialog previews the script, fingerprint and excerpt |
| Model checksum pinning | First successful download's SHA-256 is pinned (TOFU); later downloads that don't reproduce it are refused before extraction/install |
