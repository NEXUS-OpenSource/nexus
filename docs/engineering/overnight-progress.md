# Overnight run — progress and backlog

**Start.** Branch `security/ntfs-dotgit-aliases`, HEAD `ce15f49`, 38 uncommitted paths (Codex + earlier Claude work), backed up to `~/nexus-pre-overnight-2026-12/`. No AGENTS.md. Baseline on macOS: 239 Rust tests pass (2 ignored), 25 frontend, Clippy clean (macOS + Windows target). The last Windows/Linux CI (commit `175e426`) is green; later changes have not run there. Rules: no commit, no push.

| # | Task | Priority | State |
| --- | --- | --- | --- |
| 1 | Provider tool calling: normalized calls, confined read-only tools, research loop with limits | P1 | Implemented, tested (mock servers, both wire formats); live check blocked: no local model installed |
| 1a | Agent `read_file` could read `.git/config` (remote credentials) | P0 | Found by new test; fixed; regression test |
| 2 | Windows Job Object cleanup for approved commands | P1 | Deferred (unverifiable without Windows CI) |
| 3 | Windows AppContainer sandbox | P1 | Deferred (assessment in docs/platform/WINDOWS_SANDBOX.md) |
| 4 | Incremental indexing / file watcher | P2 | Discovered |

## Log

- **Tool calling.** Added `toolcall.rs` (normalised calls, OpenAI-style and Anthropic wire, usage recording) and `agents/tools.rs` (read_file, list_dir, search, find_symbol, git_status; confined, `.git` refused, secrets masked, 8 KB per result). The Research step runs a bounded loop (6 rounds, 16 calls, 64 KB, 10 min), deduplicates calls, logs every call, and falls back to plain JSON when tools are unsupported. A changed connection or a cancel stays fatal. 6 end-to-end tests and 3 wire tests added; the retry test was updated for the extra request. UI capability text and `docs/ai/PROVIDERS.md` updated.
- **Live check.** An opt-in test (`toolcall::live`, needs `NEXUS_LIVE_TOOLS_URL` and `NEXUS_LIVE_TOOLS_MODEL`) exists. It could not run: Ollama has no model installed, and downloading one was out of scope.
- **Validation:** `cargo fmt`; `cargo clippy --all-targets -- -D warnings` for macOS and `x86_64-pc-windows-gnu`; `cargo test --locked` 248 passed, 0 failed, 2 ignored.

## Next

1. Push to CI (needs approval) so the tool tests run on Windows and Linux.
2. Tools for the Architect and Review roles.
3. Ollama's native tool format.
4. Windows Job Object cleanup, then the AppContainer sandbox.
5. Incremental indexing.
