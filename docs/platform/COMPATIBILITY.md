# Platform compatibility

Evidence levels: **C** compiles · **U** unit/integration tests pass · **R** run as the real app (launch and install checks, or by hand) · **P** packaged installer built and installed. "CI" means GitHub's native runners (`windows-latest`, `ubuntu-22.04`, `macos-latest`). The last CI evidence is for commit `19275b9`/`13ac7a7` (0.2.1). The current uncommitted tree was tested on macOS only and compile- and lint-checked for Windows (`x86_64-pc-windows-gnu`).

| Feature | macOS | Windows | Linux | Implementation | Known limits |
| --- | --- | --- | --- | --- | --- |
| App start, data folder, SQLite, migrations | R, P | R, P (CI install + launch of NSIS build) | R, P (CI `.deb` install + launch, Xvfb) | Tauri app-data dir or `NEXUS_DATA_DIR`; `db.rs` migrations with pre-upgrade backup | Linux without a D-Bus session takes ~30 s to start |
| Single instance per profile | U | C | U | Per-profile lock file (Codex) | Not runtime-checked on Windows |
| Command execution (tasks, agents) | U, R | U (CI) | U (CI) | `platform::process::shell_command`: `sh -c` in its own process group; `cmd.exe /D /S /C` with UTF-8 code page | Model-suggested commands may assume Unix tools; each still needs approval |
| Cancellation and descendant cleanup | U | U (CI, `taskkill /T`) | U (CI) | `killpg` (Unix) / `taskkill /T /F` (Windows); terminals by session | Windows gives programs no chance to clean up |
| Terminal (PTY) | U, R | U (CI: ConPTY, cmd and PowerShell) | U (CI) | `portable-pty` (openpty / ConPTY); shell from `$SHELL`/account, or pwsh → powershell → cmd | Windows needs 1809+; no per-pane font settings |
| Git | U, R | U (CI, CRLF checkouts) | U (CI) | System `git`, found on PATH then Git for Windows folders; plain paths (no `\\?\`) | Needs Git installed |
| Code index and search | U, R | U (CI) | U (CI) | Ignore-aware walk, line-based extractors; a walk error fails the build and keeps the previous index; every file outcome counted in an index report (migration 13) | No file watcher or incremental update; files excluded by `.gitignore` are not counted |
| API keys | R (Keychain) | C | U needs a running Secret Service | `keyring`: Keychain / Credential Manager / Secret Service | Linux without GNOME Keyring or KWallet cannot store keys |
| Restricted / Isolated execution | U (CI, Seatbelt `sandbox-exec`) | **Not available: refused** | U (CI, bubblewrap required) | `exec/sandbox.rs` | Windows has no backend; Linux needs `bwrap` |
| Agent pipeline incl. connection pinning | U | C (tests now enabled for Windows, not yet run) | U (CI for 0.2.1; pin tests not yet) | `agents/` | Shell-based agent tests stay Unix-only |
| Model Lab runtimes | U, R | U (CI) | U (CI) | Search path plus app-bundle and `%LOCALAPPDATA%` locations | Windows hardware line lacks memory size |
| Packaging | `.dmg` (P) | NSIS `.exe` (P), `.msi` (built, not installed) | `.deb` (P), `.rpm`, `.AppImage` (built, not installed) | `tauri build` in `_build.yml` | Installers are unsigned |

## Execution levels by system

| Level | macOS | Linux | Windows |
| --- | --- | --- | --- |
| Trusted | User privileges, scrubbed environment | Same | Same |
| Restricted | Seatbelt profile: writes only to the workspace and temp, credential folders hidden | bubblewrap: read-only system view, writable binds, credential folders hidden, own PID namespace | **Refused** |
| Isolated | Restricted plus no network | Restricted plus a network namespace | **Refused** |

A saved Restricted or Isolated choice is never weakened when the backend is missing: the command is refused before it starts, and the UI shows that the level is unavailable. There is no Windows backend; the options and the plan are in [WINDOWS_SANDBOX.md](WINDOWS_SANDBOX.md).
