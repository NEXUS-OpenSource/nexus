# Windows confinement: assessment

Status: **not implemented**. Restricted and Isolated are refused on Windows; the saved level is kept and the UI says it is unavailable. This page records why, and what a real implementation needs.

## What Restricted and Isolated promise (from the macOS and Linux backends)

1. Writes only inside the agent's workspace and a temp folder.
2. Credential folders (`~/.ssh`, cloud CLIs, NEXUS data) unreadable.
3. Isolated also: no network.
4. Every descendant is confined and dies with the task.

## Options

| Mechanism | Gives | Missing | Admin needed | Verdict |
| --- | --- | --- | --- | --- |
| Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, active-process and memory limits) | Reliable descendant cleanup and resource limits | No file or network restriction | No | Useful for cleanup; **not a sandbox** |
| Restricted token (`CreateRestrictedToken`, deny-only SIDs) | Removes groups/privileges | Default user ACLs still grant the user's own files; does not hide `~/.ssh` | No | Insufficient alone |
| Low integrity level | Blocks writes to Medium-integrity objects | Reads are not blocked (credentials readable); network open | No | Insufficient for (2) and (3) |
| **AppContainer** (`CreateAppContainerProfile` + `SECURITY_CAPABILITIES` via `PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES`) | No access to user files unless an ACL grants the container SID; no network without `internetClient`/`privateNetworkClientServer` capabilities; children inherit the container | Workspace and toolchains (Git, compilers, `node`, Python) must be ACL-granted to the container SID, or builds fail; some tools refuse to run in AppContainers | No | **The only candidate** meeting (1)–(4), combined with a Job Object |
| Windows Sandbox (`.wsb`) | Strong VM isolation | Optional feature, Pro/Enterprise only, separate VM per run, seconds to start, no toolchain inside | Feature install | Not practical for test commands |

## Plan if implemented

AppContainer profile per NEXUS install; grant the workspace folder (and read+execute on chosen toolchain folders) to the container SID with `SetNamedSecurityInfoW`, removed after the task; launch via `CreateProcessW` with `STARTUPINFOEXW` carrying security capabilities, inside a kill-on-close Job Object; no network capability for Isolated, `internetClient` for Restricted.

**Required tests before claiming it** (on native `windows-latest`): write outside the workspace denied; read of a file in the user profile denied; child process inherits confinement; network refused under Isolated; cancellation kills descendants; ACL grants removed afterwards.

## Why it was not done now

It needs roughly a few hundred lines of unsafe Win32 code and ACL management whose every claim can only be verified on Windows. This environment is macOS-only, and Windows CI runs only after a push, which this assignment did not allow. Shipping an unverified "sandbox" would be the misleading state this project avoids. Job-Object-based cleanup could be added independently as a reliability (not security) improvement.
