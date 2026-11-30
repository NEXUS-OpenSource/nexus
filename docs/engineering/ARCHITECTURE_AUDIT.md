# NEXUS architecture audit

## Scope and evidence

Local NEXUS 0.2.1, commit `ce15f49`, branch `security/ntfs-dotgit-aliases`. The origin configured here is `yazhiniyanMS/nexus`. The pre-existing working edit in `agents/workspace.rs` was included in the baseline. Findings below describe the pre-change source. Validation and milestone status are in [the transformation roadmap](TRANSFORMATION_ROADMAP.md).

## Repository and workflow map

| Area | Evidence and observed behavior |
| --- | --- |
| Application shell | Root HTML loads `src/main.tsx`. React 19 mounts `App.tsx`, which owns navigation, project selection and lazy screen loading. Views call typed wrappers in `src/lib/api.ts` and `lab.ts`. Rust handlers serialize responses with Serde. `error.rs` sends errors across IPC as display strings, so the UI has limited ability to distinguish causes. |
| Desktop host | `src-tauri/src/main.rs` enters `lib.rs::run`. Setup opens the app-data database, runs recovery, initializes job tracking and registers feature commands. Tauri 2.12.5, rusqlite 0.41.1 with bundled SQLite, and portable-pty 0.9.0 are lockfile versions. Capabilities grant the main window core and dialog permissions. Production CSP restricts script and connection sources. Application handlers still own authorization. |
| Storage and recovery | `db.rs` owns one mutex-protected connection, WAL, foreign keys, busy timeout, ordered migrations and per-step transactions including the schema version. Upgrades from positive older versions use SQLite VACUUM INTO for recovery copies. Startup reconciles tasks, agents, PTYs and lab work in their respective modules. |
| Import and project lifecycle | `lib/importProject.ts` opens the native folder picker. `projects::add_project` canonicalizes the path, rejects duplicates, inserts a unique row and then analyzes. An analysis error can follow successful registration. `project_root` checks existence on use. Removal checks agent state and coordinates worktree and terminal cleanup. |
| Index, graph and search | `Intelligence.tsx` invokes `rebuild_index`. A blocking worker walks files, resolves imports against a path set and extracts symbols without a provider. One transaction replaces the project index. Symbol search reads SQLite. Reference search uses whole-word text matching. Graph construction groups import edges and caps output at 160 nodes. `search.rs` separately streams text matches from disk on a blocking worker. |
| Reports | `save_project_report` acquires the shared connection, generates graph and language summaries and collects Git facts, then prompts for an HTML destination. `intel/report.rs` renders escaped markup. Filenames, module relationships and Git metadata can be sensitive even without source text. A failed Git status read currently maps to zero uncommitted changes. |
| Git | `GitView.tsx` requests status, log, branches, diffs, stage and commit through `git.rs`. Native code launches the installed Git executable with argument arrays, disables interactive prompts and checks process status. File previews resolve inside the project. Diff output is truncated after collection. |
| Terminal | `Terminal.tsx` forwards xterm input via `term_write`. The Rust manager owns PTYs, resize and process lifecycle. Session metadata and layout live in SQLite, scrollback on disk. Caps include 16 live sessions and a 2 MiB scrollback trimming threshold. Restart recovery ends interrupted sessions. The terminal is a user shell with different privileges from an agent command. |
| Tasks and agents | `Tasks.tsx` submits step decisions to Rust. `tasks.rs` persists steps, uses in-memory approval and cancellation channels, and calls `jobs::run_command`. The separate agent driver in `agents/engine.rs` orchestrates research, planning, worktree edits, command approval, review and integration. Roles define capabilities. Model replies and repository text are inputs to that workflow. |
| Policy and providers | `exec/mod.rs` loads settings, builds task or agent policies and checks capabilities. `jobs.rs` checks the selected level before spawn. `exec/sandbox.rs` probes Seatbelt on macOS and bubblewrap on Linux. Windows has no isolation backend here. Trusted commands have user privileges. `ai.rs` implements ModelClient and HTTP adapters. `platform/secrets.rs` wraps the OS credential store. Lab inference, downloads, runtime management and benchmarks have separate modules. Benchmark token counts can be absent. |
| Build, distribution and tests | Vite and TypeScript build the UI. Cargo builds the native app and embeds frontend output. Both ecosystems have lockfiles. Five Node suites cover library and release behaviors. Rust module tests include real SQLite and Git, mock Tauri apps, PTYs and HTTP fixtures. `scripts/` covers site, version, smoke and release checks. `.github/workflows/` separates pull-request checks, packaging, release and Pages. Signing is conditional. `website/` and `docs/` hold site templates, assets, operating guides, earlier audits and release notes. |

## Confirmed findings

1. **Saved confinement can be weakened on load.** The availability check in `exec::load` replaces unavailable task and agent levels before constructing the policy. The later spawn guard sees the replacement. A correctly persisted isolation choice therefore can lose effect when backend availability changes.
2. **Backup reuse checks only path existence.** In `db::backup_before_migration`, a directory, empty file or damaged copy can satisfy the precondition for migrating the live database. This undermines the documented restore procedure.
3. **Task state has multiple independent commits.** `tasks::reset_task` updates child rows and parent status separately. Startup recovery and bulk step creation also use separate statements. A later failure can expose a partial transition.
4. **Report generation holds the shared database lock across Git processes.** `save_project_report → report_html → git_facts` runs multiple Git commands under the guard. Other requests needing SQLite must wait. The common Git helper buffers stdout before display limits apply.
5. **Index publication can hide incomplete discovery.** `intel::build_index` discards walk errors, accumulates the full path set, then takes up to 20,000 supported paths. Read failures also skip files. `store_index` atomically publishes the resulting set, including partial sets. The source cap bounds extraction but does not bound discovery memory.

## Potential risks and recommendations

The five items above are ranked in the roadmap with acceptance checks. Two further areas merit focused review. Generic settings deserialization uses defaults on malformed JSON, and execution settings reads discard database errors. A strict policy-read contract would distinguish first use from unreadable persisted choices. Agent workspace cleanup attempts to save a final diff and then removes the workspace even when diff collection or patch persistence fails. Trace each caller's retention intent before changing deletion semantics.

## Unverified assumptions and limits

This is a source and local test audit. Production incident frequency, large-repository latency, RAM consumption, provider throughput, release signing, remote CI outcomes and Windows/Linux runtime behavior require separate evidence. A working-tree snapshot cannot establish that a public release contains the same code. The frontend suite exercises selected helpers. It does not establish end-to-end coverage of every screen or IPC payload. Dependency versions were inspected locally. Current advisory status and an exhaustive security review remain open.

## Trust boundaries and remaining coverage

| Boundary | Enforced control | Residual question |
| --- | --- | --- |
| Imported repository → analysis | Ignore-aware walk; ordinary directory traversal skips links. Explicit project-relative file reads use containment checks in `resolve_inside`. Rust symbol extraction includes line-oriented regular expressions; import resolution uses the known path set. | Measure coverage for unreadable subtrees, unsupported syntax and repository changes during a scan. File counts alone cannot establish completeness. |
| Repository context → provider → agent | `Driver::ask` passes separate system and user arguments, parses typed replies, records attempts, and observes cancellation during requests and backoff. The model cannot apply a patch through its reply alone. `Driver::apply` computes the worktree diff, waits for a decision and then applies that patch. | Review each context producer for secret exposure. Local indexing and selection of an external provider have different disclosure properties. |
| Approved command → OS | Per-command timeout, environment handling and output limits run in native code. Restricted and Isolated rely on a working OS backend. The initial defaults allow Trusted task commands, and Trusted agent commands on a machine with no backend. The saved-level defect was distinct from those first-use defaults. | Run backend-required tests on native macOS and Linux. Review corrupt-policy handling before introducing organization-managed policy. |
| Local state → diagnostics and export | Task records and agent events retain execution evidence. Terminal output can persist on disk. The HTML report takes structured index and Git facts. The debug-only UI bridge is opt-in and excluded from release compilation. | Define retention and redaction requirements for command text, output and paths before offering team-wide export. |
| Source → release | Pinned Rust toolchain, lockfiles, version checks and native packaging workflows supply reproducible inputs. The release workflow writes artifact metadata. | Installer signatures, platform smoke tests and byte-for-byte reproducibility require examination of actual artifacts. |

## Tracked directory map

The baseline contains 233 tracked files. The map groups sibling directories by their repository location. Generated build output and installed dependencies are outside this inventory.

```text
root                  manifests and locks, toolchain, Vite and TypeScript config, HTML,
                      README, changelog, license, conduct and security policy
.github/              ISSUE_TEMPLATE/, workflows/, pull request template
docs/                 operating guides and architecture
  assets/             demo/, screenshots/, social/
  audit/              previous reliability and security work
  launch/             launch material, producthunt/
  project/, releases/ product planning and release records
scripts/              site build/check, version, smoke, release manifest, adoption report
src/                  main.tsx, App.tsx, index.css
  components/, lib/   UI components, IPC clients and shared frontend behavior
  views/              workflow screens, lab/, settings/
src-tauri/            Rust manifest and lock, build script, Tauri config, Windows manifest
  capabilities/       desktop window grants
  icons/              platform packaging assets
  src/                native entry, state, persistence, projects, Git, tasks, PTY and jobs
    agents/, exec/    agent workflow, roles, worktrees, policy and sandbox adapters
    intel/, lab/      extraction, resolution, retrieval, graph, report and model tools
    platform/         directories, paths, shells, secrets, processes and notifications
tests/                Node tests for lab, platform, release, sharing and terminal layout
website/              public site sources
```
