# NEXUS transformation roadmap

This milestone targets two failures that affect developer control and recovery. Priorities reflect the local 0.2.1 source. The first two fixes are isolated to existing backend entry points and require no schema change, dependency upgrade or UI migration.

| Rank | Status | Impact and implementation | Acceptance evidence |
| --- | --- | --- | --- |
| 1 | Implemented for readable saved policies | Losing a sandbox backend could silently weaken confinement. Separate validation of persisted numeric/environment settings from the availability check used when saving. Preserve task and agent levels until the native runner checks availability. | Persist Isolated and Restricted in SQLite and follow both into their command policies. A backend-unavailable baseline returned Trusted for both. On the host with no usable backend, the regression also calls the real job runner for both policies and verifies refusal before spawn. |
| 2 | Implemented | A stale or interrupted backup could leave a user without the expected recovery copy. Check an existing destination with filesystem metadata and a read-only SQLite connection before migration. Require a compatible old version, the baseline project columns and a passing integrity check. Failed checks preserve both files and explain recovery. | Open a real prior-version database with an empty, corrupt, directory or unrelated database at the destination. Refuse the upgrade. Retry using a valid old snapshot and verify the backup bytes and upgraded schema. These checks establish readability and structure; they do not authenticate backup provenance. |
| 3 | Next reliability change | Task reset, restart reconciliation and plan insertion can commit partial changes. Wrap each logical transition in a transaction and keep slow operations outside it. Moderate change because several IPC paths share step persistence. | Inject a second-write failure, reopen SQLite and compare both parent and children with the complete previous state. Exercise retries and concurrent start/reset. |
| 4 | Queued | Report generation blocks all database users during Git inspection. Capture a database snapshot, release the connection, then collect bounded Git facts on a blocking worker. Represent unavailable facts explicitly. | Delay Git in a controlled fixture and verify an unrelated DB command completes while the report waits. Test missing Git, failed status and large output. Preserve report content on successful reads. |
| 5 | Queued | Index discovery suppresses walk failures and rebuilds the whole stored index. First expose coverage and distinguish a failed scan from a valid empty tree. Profile full and one-file-change scans before introducing incremental storage. | Test readable, removed and unreadable subtrees, deletion and the file cap. Verify failed rebuilds retain the previous usable index. Record scan/store latency and peak memory on a fixed fixture. |

## Subsequent milestones

- **Strict execution policy reads.** Distinguish missing settings from malformed JSON and database failures. Provide a recoverable settings error and refuse command dispatch when policy is unreadable. Test both task and agent IPC paths before changing existing preferences behavior.
- **Recoverable agent workspaces.** Specify when a declined run may be discarded and when its diff must survive. Propagate patch-write and cleanup failures and retain a recoverable path. Verify restart after each failure.
- **Contract and release checks.** Add workflow-level tests at the UI/IPC boundary for import after analysis failure, cancellation, and approval after a restart. Run process and sandbox checks on native runners and inspect signed release artifacts before making platform or distribution claims.
- **Team configuration.** Sequence shared policy and audit retention after reliable local policy loading and failure reporting. A hosted service or identity provider has no demonstrated dependency in this milestone.

## Local validation

Validation used an isolated copy with the original uncommitted workspace edit. Test fixtures used temporary directories and SQLite files. Cargo ran offline against the lockfile.

| Check | Result |
| --- | --- |
| Frontend baseline | `npm test` passed 25 of 25 with zero skipped. `npm run build` passed TypeScript checking and Vite production bundling. |
| Rust baseline | `cargo test --offline --locked --manifest-path src-tauri/Cargo.toml --lib` reported 174 passed, 33 failed and 2 ignored. Of the failures, 27 occurred with loopback network fixtures denied and six involved process discovery or cleanup. |
| Regression evidence | Both new tests failed on the pre-fix implementation. With the fixes, all 11 tests selected by `--lib -- db::tests:: exec::tests::` passed, including migration, rollback and policy validation tests. |
| Static checks | Rust formatting, Clippy on all targets with warnings denied, Git whitespace checks and the repository's version consistency script passed. |
| Load fixture | The repository's ignored `stress_tests::load_baseline` passed when run separately in release mode. One run generated 20,000 source files, 20,000 symbols and 10,000 imports. Analysis took 440.6 ms, index construction 523.4 ms, SQLite storage 32.5 ms and symbol search 1.1 ms. Literal and regex content search took 367.4 ms and 97.9 ms. Git status with 20 changed files took 54.3 ms. This single synthetic run provides a local reference point; production latency and peak memory remain unmeasured. |
| Rust full rerun | With loopback fixtures permitted, 203 passed, 6 failed and 2 were ignored. All six also failed before the changes. The final source passed all 203 other enabled tests in a separate run explicitly filtering those six. |
| Native build | Debug and optimized release Cargo builds completed on this macOS host. Installer packaging, signing, interactive desktop smoke testing and Windows/Linux execution were outside this validation run. |

### Outstanding test failures

The host denied execution of `/bin/ps`; `pgrep` also reported that it could not obtain the process list. The following checks require independent confirmation on a native host with process visibility. The observation explains a missing test prerequisite, but does not establish that cleanup succeeds elsewhere.

- Jobs — `a_child_that_left_the_process_group_is_stopped_too`, `commands_left_by_a_crash_are_stopped_at_the_next_start`
- Model Lab — `a_left_behind_server_is_stopped_at_the_next_launch`
- Terminal — `close_deletes_the_session_and_its_scrollback`, `kill_stops_foreground_and_background_jobs`, `removing_the_project_stops_its_shells`

The two default-ignored tests were the load fixture (separately executed) and the manual report writer. Sandbox-dependent tests can also return early when no backend is available. The saved-policy regression exercised that unavailable-backend path, including command refusal. Actual confinement enforcement still requires a backend-capable runner.
