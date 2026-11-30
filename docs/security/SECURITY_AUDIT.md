# Security audit — 2026-11-30

Scope: the current uncommitted tree. Earlier audits are in [../audit/SECURITY_AUDIT.md](../audit/SECURITY_AUDIT.md).

| # | Finding | Severity | Status | Regression test |
| --- | --- | --- | --- | --- |
| 1 | An agent run re-read its connection on every model call; editing the URL moved later calls, including from a local endpoint to a remote one without consent. | High (code sent to an unconsented destination) | Fixed: run-level pin, check before each attempt, explicit rebind | `agents::tests::an_endpoint_edit_mid_run…`, `a_connection_moved_off_this_machine…`, `a_retry_never_follows…`, and four more |
| 2 | Connections saved by 0.1.0 were not normalised; a pinned URL could carry `user:pass@` or `?key=` into task logs and errors. | Medium | Fixed: URLs redacted wherever shown | `agents::binding::tests::pinned_urls_are_redacted_wherever_they_are_shown` |
| 3 | The codebase report ran Git under the shared database lock, stalling every other operation (availability). | Low | Fixed | `intel::tests::git_facts_are_collected_outside_the_report…` |
| 4 | Agent prompts did not mark repository content as untrusted data. | Low (defence in depth; approval gates already bound the impact) | Fixed | `agents::tests::injected_repository_instructions_cannot_bypass_approval_or_change_settings` |

| 5 | The project-import folder dialog ran in the webview and `add_project` accepted any path, so code running in the webview could import and then read any folder the user can read. | Low (needs prior code execution in the webview, which loads only bundled code under a strict CSP) | Fixed: `import_project` opens the dialog in Rust; release builds refuse a path from the webview | `projects::tests::release_builds_refuse_a_folder_path_from_the_webview` (runs under `cargo test --release`) |
| 6 | Indexing dropped unreadable, binary, oversized and over-limit source files and symlinks without a trace, so maps and answers looked complete when they were not. | Low (integrity of results, not confidentiality) | Fixed: per-file outcome report stored with the index and shown in Intelligence | `intel::tests::the_index_report_accounts_for_every_file` |

Command inventory: [COMMANDS.md](COMMANDS.md) (127 commands, inputs and validation per module).

**Checked and found already safe:** cross-origin redirects with credentials (refused, tested); oversized response bodies (capped); malformed and non-JSON replies (clear errors without the key, now tested per provider); key rotation (takes effect on the next request; nothing cached; tested); saved isolation level when the backend is missing (refused, not downgraded).

**Dependencies.** `cargo audit` (RustSec database of 2026-11-30): 0 vulnerabilities. Warnings: unmaintained `chrono` (direct; no replacement chosen), `proc-macro-error`, `zbus_names`, `zvariant`, `zvariant_derive` (transitive via Tauri/keyring), and unsound `glib` 0.18 (transitive via GTK on Linux). `npm audit`: 0 vulnerabilities. No upgrades were made; each would need its own compatibility review.

**Not done:** fuzzing; Windows confinement; adversarial filesystem races (TOCTOU between path check and write) beyond the existing symlink checks; a review of every Tauri command's input validation.
