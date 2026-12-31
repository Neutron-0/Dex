# Security Policy

## Reporting a vulnerability

Please report security issues privately instead of opening a public issue:

- Use GitHub's **Report a vulnerability** button on the Security tab of this
  repository (private vulnerability reporting), or
- Open a GitHub issue titled "Security report" with only a high-level summary
  and ask for a private channel.

Please include: affected version, component (bridge, IPC command, tool,
skill execution, settings storage), reproduction steps, and impact. Do not
attach real API keys, tokens, or private data to reports — redacted evidence
is enough.

Supported version: the latest release.

---

## Security & privacy architecture

Dex is a local-first desktop agent. Core principle: local-first, zero secret leakage, strict egress boundary.

### 1. Inbound capture & outbound egress gates

- **PrivacyGate** verifies explicit user policy before any hardware signal is captured (audio, screen, window title inspection, file access). Disallowed signals are dropped or redacted (`[Protected Window]`).
- **DataEgressPolicy** checks every outbound request (`LLM`, `web fetch`). When Local-Only mode is active, cloud egress is blocked. When cloud is permitted, untrusted endpoints are blocked and payloads pass through `SecretRedactor`.

### 2. Redacted credential patterns (`SecretRedactor`)

`SecretRedactor` scans outbound payloads and `read_file` output before they reach any observation surface:

- OpenAI API keys (`sk-...`), Anthropic API keys (`sk-ant-...`)
- GitHub personal access tokens (`ghp_...`, `gho_...`)
- Google Cloud API keys (`AIza...`), AWS access keys (`AKIA...`)
- Slack tokens (`xoxb-...`, `xoxp-...`)
- Private RSA/EC key headers (`-----BEGIN PRIVATE KEY-----`)
- Bearer tokens and Dex bridge tokens (`dex_` + 32 hex chars)
- Delimiter-embedded secrets: JSON values (`{"api_key":"sk-..."}`), `KEY=value` assignments, URL passwords (`scheme://user:pass@host`), and inline `Bearer` values

### 3. Local bridge authorization & request framing

The local bridge (`src-tauri/src/native/local_bridge.rs`, `127.0.0.1:32123`) is the only HTTP surface of Dex, protected by least-privilege per-install tokens (`goal` scope, `read` scope). Input-injection endpoints additionally require `allow_bridge_actuation` (default off).

| Rule | Enforcement |
|------|-------------|
| Token auth per request | Every non-`/health` route requires `Authorization: Bearer <token>` or `X-Dex-Auth: <token>`, checked per request (never cached per connection) |
| Per-route scope | `read` token cannot POST `/api/goal`; `goal` token cannot read the screen |
| Strict HTTP framing | Duplicate `Content-Length`, non-numeric lengths, `Transfer-Encoding`, and truncated bodies are rejected before routing |
| Bounded bodies | Requests capped at 512 KB (`413`), responses at 16 MB |
| Bounded captures | Screenshots run on `spawn_blocking`, max 2 concurrent, max 4M pixels |
| Bounded dry runs | Max 4 concurrent dry-run executions (`409` when exceeded) |
| Deadlines | 3 s headers, 10 s full request, 15 s response write |
| Slow-loris defence | Unauthenticated requests refused as soon as headers arrive |
| Goal validation | `/api/goal` rejects malformed (`400`) and oversized (`413`) goals without echoing another run's goal |
| Token lifecycle | Generation and revocation hold the store lock across disk and memory updates; failed delete empties the token file |

### 4. Workspace-scoped enumeration & sensitive path policy

| Rule | Enforcement |
|------|-------------|
| Workspace-scoped metadata | `list_directory`, `search_files`, and `git_status` are Tier 0 inside the authorized workspace and Tier 3 (approval required) outside it |
| Bounded enumeration | `list_directory`: max 2,000 entries after scanning 50,000; `search_files`: max 20,000 canonicalized directories |
| Symlink/junction containment | Search roots are canonicalized before walking so links cannot escape the workspace |
| Sensitive paths | Single `path_is_blocked` policy (raw deny list, trailing dot/space aliases, `bridge.token`/`bridge.goal.token`/`bridge.read.token`, `.env` except templates, browser secret stores such as `Local State`, any `*.token`, NTFS alternate data streams) guards `read_file`, `write_file`, `code_edit`, and `apply_patch` |
| Canonical re-check | Resolved path is re-checked after canonicalization |
| Verification checks | `VerificationSpec::FileExists` refuses protected paths and anything outside the authorized workspace |
| App launch allowlist | Only friendly aliases (Spotify, Chrome, VS Code, etc.) are Tier 1; explicit paths, protocols, quoted/trailing-dot forms, executable extensions, and unlisted programs are Tier 3 across `launch_app`, `computer_use`, voice "open X", and bridge `/api/app` |
| Loopback fetch approval | `fetch_url` to loopback/private/link-local hosts or `.local`/`.lan`/`.internal` names is Tier 3; public URLs stay Tier 0 |
| Handle-verified file I/O | Reads/writes open the file first and verify the handle's final path against the policy-checked path before transferring bytes |
| Provider API keys | DPAPI-encrypted at rest; never returned to the frontend (masked DTO with `has_api_key` flags) |
| Self-engineered skills | Generation registers without executing; execution is approval-gated with script preview, fingerprint, and excerpt; refused on the voice path |
| Model checksum pinning | First successful download's SHA-256 is pinned (TOFU); later downloads that don't match are refused before install |
| Secret scanning | `npm run verify` runs `scripts/check-secrets.ps1` over the tree |
