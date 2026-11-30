# Threat model (current)

The earlier, longer analysis is in [../audit/THREAT_MODEL.md](../audit/THREAT_MODEL.md). This page is the current summary.

**Assets.** Source code of imported projects; API keys; the user's machine (files, processes, network); NEXUS's database (tasks, history, settings); the integrity of the user's working tree.

**Trust boundaries and controls.**

| Boundary | Untrusted side | Controls in place |
| --- | --- | --- |
| Project → agents | Repository text, READMEs, build output | Content goes to models as data; prompts say it is not instructions. Role capabilities, an approval gate for the plan, every command and the final diff. Edits only in an isolated worktree with path, `.git` and symlink checks. |
| Model → NEXUS | Model replies | Parsed into typed JSON; a reply cannot run a command or write the project, only propose. Commands run only after approval at the saved execution level. |
| NEXUS → provider | Provider configuration, endpoints | URLs normalised (no credentials, query or fragment); same-origin redirects only, so keys and bodies are never forwarded; response size caps; runs pinned to one endpoint with remote consent. |
| NEXUS → OS | Approved commands | Trusted, Restricted or Isolated; Restricted/Isolated refused where no backend exists; scrubbed environment; timeouts; process-tree kill. |
| Terminal | The user's own shell | Intentionally unsandboxed; only the Terminal screen writes to it. |
| Credentials | — | OS key store only; redacted from errors, logs, pins and diagnostics. |
| Database | Crashes, concurrent use | Transactions per transition, startup recovery, verified pre-migration backups, per-profile lock. |

**Assumptions.** The user's account and OS are not compromised; the user reads what they approve; providers they configure are the ones they intend to send code to.

**Residual risks.** Approved Trusted commands have the user's full privileges; Windows has no confinement for agent commands; the prompt rule against injected instructions reduces but cannot eliminate a model being persuaded, so approval remains the boundary; supply-chain risk in transitive dependencies (see the audit).
