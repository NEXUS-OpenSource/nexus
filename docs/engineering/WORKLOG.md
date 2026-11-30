# Engineering work log — continuation after the Codex milestone

Baseline: the uncommitted Codex working tree on `security/ntfs-dotgit-aliases` (HEAD `ce15f49`), preserved untouched and backed up outside the repository before any edit. All changes below are uncommitted.

## 1. Agent runs could change endpoint mid-run (P0/P1) — fixed

**Failure mode.** A run stored only `provider_id`. `ProviderClient` re-read the provider row on every model call, so an edit to the connection's URL or protocol after the task was created redirected later calls. That included a local endpoint being moved to a remote host: project code went to a destination the task never got consent for, because the remote-consent check ran only at creation. Retries took the same path, and run history could not say which endpoint was used.

**Fix.**
- Migration 12 adds `endpoint_kind`, `endpoint_url` and `remote_ok` to `agent_runs`. Creation pins kind, URL, model and consent. No credential is copied; API keys are still read from the OS store per request, so key rotation for the same endpoint keeps working.
- `agents/binding.rs` holds the pin, `check`, and `BoundClient`, which replaces the unpinned `ProviderClient`.
- `ModelClient::verify` runs before every attempt, and `complete` checks again right before sending. A removed, disabled or changed connection, or a remote one without consent, stops the run at once (no retries) with an actionable message.
- `agent_rebind` is the only way to move a stopped task; it requires consent for remote endpoints and logs old → new.
- Runs created before pinning adopt a local connection automatically on first start; a remote one needs an explicit rebind.
- Pinned URLs are redacted in logs and errors, because 0.1.0 stored URLs without normalisation.
- The UI shows the pinned endpoint, flags a changed connection, and offers "Change connection" on stopped tasks.

**Tests (real local HTTP servers through the production client).** Endpoint edit while waiting for approval; move to a remote host; disable then delete; edit during retry back-off; restart recovery with an edit made while closed; legacy local and remote runs; rebind refused while running or after cancel; URL redaction. A self-deadlock in the first version of `agent_rebind` (database guard held across `load_run`) was caught by these tests and fixed.

## 2. Codebase report held the database lock while running Git (P1) — fixed

**Failure mode.** `report_html` ran up to seven Git processes, including `git log` over the whole history, while holding the single shared SQLite connection. Every other command and running agent waited. A failed `git status` was rendered as "0 uncommitted changes".

**Fix.** Git facts are collected first, on a blocking worker, without the lock; `report_html` takes them as input. A failed status is shown as unknown. A regression test covers a real repository, a non-repository and the unknown rendering.

## Validation (macOS 27.2.1, Apple M5 Pro, 24 GB)

| Command | Result |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --locked -- -D warnings` | pass |
| `cargo test --locked` | 233 passed, 0 failed, 2 ignored (load fixture and manual report writer) |
| `cargo check --tests --locked --target x86_64-pc-windows-gnu` | pass (compile only) |
| `cargo build --release --locked` | pass |
| `npm test` / `npm run build` | 25 passed / pass |
| `git diff --check`, `node scripts/check-version.mjs` | pass |

**Load fixture.** `cargo test --release --lib stress_tests::load_baseline -- --ignored`, 5 runs, each on a freshly generated fixture (20,000 files in 400 folders, 20,000 symbols, 10,000 imports). Medians, with ranges in parentheses: analyse 751 ms (750–790), build index 881 ms (863–925), store index 34 ms (34–35), symbol search 1.2 ms, literal content search 692 ms (679–701), regex search 177 ms (173–178), git status 53 ms (53–59). Each run is a single sample; peak memory was not measured.

## Remaining risks

- Windows and Linux runtime behaviour of these changes is unverified locally; Windows was compile-checked only.
- Report generation now runs Git before the lock, but a very large history still takes as long as `git log` does; the output is not yet bounded.
- Index discovery still discards walk errors and can publish a partial index (roadmap item 5).
- `save_provider` does not warn that active tasks on an edited connection will stop at their next model call; the task view shows it afterwards.

---

## 2026-11-30 (second pass) — providers, security regressions, cross-platform tests

- **Checked, already safe (no change):** cross-origin redirects with credentials are refused and tested; response bodies are size-capped; saved isolation levels are refused, not downgraded, when no backend exists; execution-policy reads are strict.
- **xAI and Gemini added** as kinds using each provider's documented endpoint. xAI's OpenAPI spec lists `/v1/chat/completions` and `/v1/models`; Google documents its OpenAI-compatible Gemini endpoint. Gemini's `models/` prefix is stripped. Preset metadata now states the wire format, docs link, and what NEXUS actually uses: text and JSON only, no tool calling or vision.
- **Test-only in-memory secret store**, so authenticated requests and key rotation are tested without touching the developer's keychain.
- **Provider wire tests** against local servers: Bearer vs `x-api-key` headers, paths, usage, 401/429/non-JSON errors without the key, and key rotation.
- **Prompt injection:** every agent system prompt now marks repository content as untrusted data. A regression test (malicious README plus an obedient model) shows the command still waits for approval, nothing runs when declined, and execution settings are unchanged.
- **Windows coverage:** `agents/tests.rs` is no longer Unix-only. Shell- and symlink-based tests stay `#[cfg(unix)]`; connection-pinning and injection tests will also run on Windows CI. Clippy is clean for `x86_64-pc-windows-gnu`.
- **Dependencies:** `cargo audit` 0 vulnerabilities (6 warnings documented in `docs/security/SECURITY_AUDIT.md`); `npm audit` 0.
- **Docs:** `docs/platform/COMPATIBILITY.md`, `docs/ai/PROVIDERS.md`, `docs/security/THREAT_MODEL.md`, `docs/security/SECURITY_AUDIT.md`.
- **Validation (macOS):** fmt; Clippy `-D warnings` for macOS and the Windows target; 238 Rust tests passed, 0 failed, 2 ignored; release build; 25 frontend tests; type-check; frontend build; `git diff --check`.
- **Not verified:** nothing in this tree has run on Windows or Linux (CI needs a push); no live provider calls; no Windows confinement exists.

---

## Phase 2 (2026-12) — index report, import path, CI, assessments

- **Index report (fixed, migration 13).** Unreadable, binary, oversized and over-limit source files, and symlinks, were dropped silently. Every file found by the walk now lands in one counted bucket; up to 20 example paths are kept for unreadable and over-limit files. The report is stored with the index, returned by `index_status`, and shown as a warning in Intelligence when sources were missed. Test: `intel::tests::the_index_report_accounts_for_every_file`.
- **Import path (fixed).** `import_project` opens the folder dialog in Rust; release builds refuse `add_project` paths from the webview (debug keeps them for tests). Test: `projects::tests::release_builds_refuse_a_folder_path_from_the_webview`, run with `cargo test --release`.
- **CI.** The macOS pull-request job now runs Clippy and the full Rust suite with the sandbox required, instead of five modules.
- **Docs.** `docs/security/COMMANDS.md` lists all 127 webview commands, generated from `lib.rs`. `docs/platform/WINDOWS_SANDBOX.md` is an assessment only: AppContainer plus a Job Object is the viable design; not implemented because it cannot be verified here.
- **Not done:** provider tool calling (design recorded in `docs/ai/PROVIDERS.md`); Windows confinement; incremental indexing and a file watcher; new stress scenarios.
- **Validation (macOS):** fmt; Clippy `-D warnings` for macOS and the Windows target; 239 Rust tests passed, 0 failed, 2 ignored; the release-mode projects tests (7) passed; release build; 25 frontend tests; type-check; frontend build; `git diff --check`.
- **Load fixture:** 3 release runs. Medians: analyse 687 ms, build index 782 ms (including the new report), store 30.5 ms.
- **Not run:** Windows and Linux CI for these changes; no push was allowed.
