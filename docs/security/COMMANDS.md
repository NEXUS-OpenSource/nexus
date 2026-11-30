# Commands exposed to the webview

Generated from `src-tauri/src/lib.rs` (`generate_handler!`), 127 commands. The webview can call nothing else: it has no file-system, shell or HTTP access of its own (capabilities: `core:default` and `dialog:default` only; notifications and opening links are done from Rust).

Inputs are the parameters the webview controls. "Sensitive inputs" flags parameters that name paths, URLs, credentials, shell text or approvals; each of those is validated in Rust (see the module notes below).

## platform

Feedback links are fixed pages; diagnostics are redacted and shown before they are copied.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `platform_info` | — | — |
| `feedback_info` | — | — |
| `open_feedback` | kind | — |
| `onboarding_done` | — | — |
| `onboarding_finish` | — | — |

## projects

Paths are canonicalised and confined to the project root (`resolve_inside`, `ProjectFiles` with `O_NOFOLLOW`/final-path checks). **Note:** the folder dialog for import runs in the webview and `add_project` accepts whatever path it is given, so code running in the webview could import and then read any folder the user can read. The webview loads only bundled code under a strict CSP with no remote scripts; an injection into it would be needed first. Moving the import dialog into Rust (as `export_text` already does) would close this; not done yet.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `list_projects` | — | — |
| `add_project` | path | any folder path (see note) |
| `remove_project` | id | — |
| `analyze_project` | id | — |
| `list_dir` | project_id, path | path in project |
| `read_file` | project_id, path | path in project |

## search

Reads only imported project folders; size and match caps.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `search` | query, regex, case_sensitive, project_ids | — |

## git

Runs the system `git` with argument arrays (no shell); paths must be inside the project.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `git_status` | project_id | — |
| `git_branches` | project_id | — |
| `git_log` | project_id, limit | — |
| `git_diff` | project_id, path, staged, untracked | path in project |
| `git_show` | project_id, hash | — |
| `git_stage` | project_id, paths | path in project |
| `git_unstage` | project_id, paths | path in project |
| `git_commit` | project_id, message | — |

## intel

Reads the index and confined files; `export_text`/`save_project_report` write only where the user picks in a native save dialog opened by Rust.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `rebuild_index` | project_id | — |
| `index_status` | project_id | — |
| `search_symbols` | project_id, query, kind, limit | — |
| `find_references` | project_id, name | — |
| `dependency_graph` | project_id, level, depth, externals | — |
| `file_context` | project_id, path | path in project |
| `find_context` | project_id, question, focus_path | — |
| `ask_codebase` | project_id, question, provider_id, model, focus_path, approved_endpoint | — |
| `architecture_doc` | project_id, provider_id, model, approved_endpoint | — |
| `export_text` | suggested_name, content | — |
| `save_project_report` | project_id, open | — |

## agents

Runs, steps and approvals. Commands and project writes happen only after `agent_decide` approvals; connection changes only through `agent_rebind`.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `agent_roles` | — | — |
| `list_agent_runs` | — | — |
| `get_agent_run` | id | — |
| `create_agent_run` | project_id, outcome, provider_id, model, allow_remote | — |
| `agent_decide` | run_id, step_id, approved | approval decision |
| `agent_pause` | run_id | — |
| `agent_resume` | run_id | — |
| `agent_rebind` | run_id, provider_id, model, allow_remote | — |
| `agent_cancel` | run_id | — |
| `delete_agent_run` | id | — |
| `agent_diff` | run_id | — |

## terminal

`term_write` is the only input into a shell and is the user typing. Shells are limited to those `term_shells` offers.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `term_list` | project_id | — |
| `term_open` | project_id, cwd, cols, rows, shell | path in project |
| `term_shells` | — | — |
| `term_write` | id, data | shell text |
| `term_resize` | id, cols, rows | — |
| `term_kill` | id | — |
| `term_close` | id | — |
| `term_rename` | id, title | — |
| `term_scrollback` | id | — |
| `term_search` | project_id, query | — |
| `term_layout_get` | project_id | — |
| `term_layout_set` | project_id, layout | — |

## settings



| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `app_prefs_get` | — | — |
| `app_prefs_set_start` | start_view | — |
| `app_prefs_set_last_view` | view | — |
| `onboarding_reset` | — | — |

## exec

Execution settings; unavailable isolation levels are refused, never weakened.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `exec_capabilities` | — | — |
| `exec_settings_get` | — | — |
| `exec_settings_set` | settings | — |

## lab

Provider URLs are normalised; remote requests need consent; downloads go to the model folder only, checked names (`safe_name`).

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `lab_kinds` | — | — |
| `lab_settings_get` | — | — |
| `lab_settings_set` | default_provider_id, default_model, params | — |
| `lab_hardware` | — | — |
| `lab_models_list` | — | — |
| `lab_models_refresh` | — | — |
| `lab_model_favorite` | key, favorite | API key |
| `lab_model_remove` | key | API key |
| `lab_runtimes` | — | — |
| `lab_runtime_start` | spec | — |
| `lab_runtime_stop` | id | — |
| `lab_runtime_logs` | id | — |
| `lab_runtime_dismiss` | id | — |
| `lab_runtime_loaded` | provider_id | — |
| `lab_runtime_unload` | provider_id, model | — |
| `lab_storage_info` | — | — |
| `lab_storage_choose` | — | — |
| `lab_storage_reset` | — | — |
| `lab_storage_delete` | name | — |
| `lab_hf_search` | query | — |
| `lab_hf_files` | repo | — |
| `lab_downloads` | — | — |
| `lab_download_file` | url, name, sha256 | URL |
| `lab_download_ollama` | provider_id, model | — |
| `lab_download_resume` | id | — |
| `lab_download_cancel` | id | — |
| `lab_download_remove` | id | — |
| `lab_infer_start` | request | — |
| `lab_infer_cancel` | id | — |
| `lab_sessions` | — | — |
| `lab_session_get` | id | — |
| `lab_session_save` | session | — |
| `lab_session_delete` | id | — |
| `lab_bench_start` | input | — |
| `lab_bench_cancel` | id | — |
| `lab_bench_list` | — | — |
| `lab_bench_get` | id | — |
| `lab_bench_delete` | id | — |
| `lab_bench_export` | id, format | — |
| `lab_bench_export_text` | id, format | — |

## ai

API keys go straight to the OS store and are never returned; URLs normalised (no credentials, query, fragment).

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `list_providers` | — | — |
| `save_provider` | input | API key |
| `delete_provider` | id | — |
| `set_provider_enabled` | id, enabled | — |
| `test_provider` | id | — |
| `list_models` | provider_id | — |
| `detect_local` | — | — |
| `chat` | provider_id, model, system, messages | — |
| `usage_summary` | — | — |

## tasks

Each command step needs approval before it runs at the saved execution level.

| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `list_tasks` | — | — |
| `get_task` | id | — |
| `create_task` | title, description, project_id | — |
| `delete_task` | id | — |
| `add_step` | task_id, title, command | shell text |
| `delete_step` | task_id, step_id | — |
| `suggest_steps` | task_id | — |
| `plan_with_ai` | task_id, provider_id, model, approved_endpoint | — |
| `run_task` | id | — |
| `cancel_task` | id | — |
| `set_task_timeout` | id, timeout_secs | — |
| `approve_step` | task_id, step_id, approved | approval decision |
| `reset_task` | id | — |
| `relink_task` | id, project_id | — |

## activity



| Command | Inputs | Sensitive inputs |
| --- | --- | --- |
| `list_activity` | limit | — |
| `clear_activity` | — | — |
| `get_stats` | — | — |
