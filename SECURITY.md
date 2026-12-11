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

## Scope notes

Dex is a local-first desktop agent. Relevant trust boundaries:

- The **local HTTP bridge** (`127.0.0.1:32123`) is token-authenticated;
  input-injection endpoints additionally require the
  `allow_bridge_actuation` privacy opt-in (default off).
- **Provider API keys** are DPAPI-encrypted at rest and never returned to
  the frontend (masked DTO with `has_api_key` flags).
- **Skills** execute scripts from disk; catalog-ingested skills are
  approval-gated in the agent loop and refused on the voice path.
- Secrets must never be committed. `npm run verify` runs
  `scripts/check-secrets.ps1` over the tree.

Supported version: the latest release.
