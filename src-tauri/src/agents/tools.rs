//! Read-only tools the Research agent may request through provider tool calling.
//!
//! The model only *asks*; this module decides. Every tool reads inside the project root through
//! the same confinement as the rest of NEXUS (no `..`, absolute paths, `.git`, or symlink escapes),
//! masks credential-looking text, and caps its output. None writes, runs a command or reaches the
//! network: changes and commands stay with the Developer and Testing steps and their approvals.

use crate::platform::project_files::{ProjectFiles, Skip};
use crate::toolcall::{ToolCall, ToolResult, ToolSpec};
use crate::{intel, projects, AppState};
use serde_json::{json, Value};
use std::path::Path;

/// Cap on one tool result, in bytes.
pub const RESULT_LIMIT: usize = 8_000;
/// Cap on bytes `search` reads from disk per call.
const SEARCH_READ_LIMIT: u64 = 24 * 1024 * 1024;
const SEARCH_MATCHES: usize = 40;
const LIST_ENTRIES: usize = 200;

pub fn specs() -> Vec<ToolSpec> {
    let path = |what: &str| json!({"type": "string", "description": what});
    vec![
        ToolSpec {
            name: "read_file",
            description: "Read a text file in the project. Optional 1-based line range. Output is capped.",
            schema: json!({"type": "object", "properties": {
                "path": path("Project-relative path, e.g. src/main.rs"),
                "start_line": {"type": "integer", "minimum": 1},
                "end_line": {"type": "integer", "minimum": 1}
            }, "required": ["path"], "additionalProperties": false}),
        },
        ToolSpec {
            name: "list_dir",
            description: "List the entries of a project folder (\"\" for the root).",
            schema: json!({"type": "object", "properties": {"path": path("Project-relative folder")}, "required": ["path"], "additionalProperties": false}),
        },
        ToolSpec {
            name: "search",
            description: "Case-insensitive literal text search across indexed source files. Returns path:line: text matches.",
            schema: json!({"type": "object", "properties": {"query": {"type": "string", "minLength": 2}}, "required": ["query"], "additionalProperties": false}),
        },
        ToolSpec {
            name: "find_symbol",
            description: "Find functions, types and other definitions by name in the code index.",
            schema: json!({"type": "object", "properties": {"name": {"type": "string", "minLength": 1}}, "required": ["name"], "additionalProperties": false}),
        },
        ToolSpec {
            name: "git_status",
            description: "Current branch and changed files (git status --porcelain).",
            schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
        },
    ]
}

fn cap(mut text: String) -> String {
    text = projects::mask_secrets(&text);
    if text.len() > RESULT_LIMIT {
        let mut cut = RESULT_LIMIT;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push_str("\n… output truncated …");
    }
    text
}

fn str_arg<'a>(args: &'a Value, key: &str) -> std::result::Result<&'a str, String> {
    args.get(key).and_then(|v| v.as_str()).ok_or_else(|| format!("missing string argument \"{key}\""))
}

/// A project-relative path an agent may name. Git's own folder is off limits: its config can hold
/// remote credentials and hooks are executable. (Other confinement is done by the readers.)
fn agent_path(raw: &str) -> std::result::Result<&str, String> {
    let path = raw.trim().trim_matches('/');
    if path.split(['/', '\\']).any(|part| part.eq_ignore_ascii_case(".git")) {
        return Err("Git's own folder (.git) is not available to agents".into());
    }
    Ok(path)
}

/// Run one requested call. Never fails: problems become an error result the model can read.
pub fn run(state: &AppState, project_id: &str, root: &Path, call: &ToolCall) -> ToolResult {
    let outcome = match &call.args {
        Err(e) => Err(e.clone()),
        Ok(args) => dispatch(state, project_id, root, &call.name, args),
    };
    match outcome {
        Ok(content) => ToolResult { id: call.id.clone(), name: call.name.clone(), content: cap(content), is_error: false },
        Err(e) => ToolResult { id: call.id.clone(), name: call.name.clone(), content: format!("Error: {e}"), is_error: true },
    }
}

fn dispatch(state: &AppState, project_id: &str, root: &Path, name: &str, args: &Value) -> std::result::Result<String, String> {
    let allowed: &[&str] = match name {
        "read_file" => &["path", "start_line", "end_line"],
        "list_dir" => &["path"],
        "search" => &["query"],
        "find_symbol" => &["name"],
        "git_status" => &[],
        other => return Err(format!("unknown tool \"{other}\"; available: read_file, list_dir, search, find_symbol, git_status")),
    };
    if let Some(extra) = args.as_object().and_then(|o| o.keys().find(|k| !allowed.contains(&k.as_str()))) {
        return Err(format!("unexpected argument \"{extra}\""));
    }
    let files = ProjectFiles::new(root).map_err(|e| format!("cannot open the project: {e}"))?;
    match name {
        "read_file" => {
            let path = agent_path(str_arg(args, "path")?)?;
            let text = files.read_text(Path::new(path), crate::projects::MAX_TEXT_BYTES).map_err(|e| match e {
                Skip::TooLarge => "file is too large to read".to_string(),
                Skip::Binary => "file looks binary".to_string(),
                Skip::Unreadable(e) => format!("cannot read \"{path}\": {}", e.kind()),
            })?;
            let line = |k: &str| args.get(k).and_then(|v| v.as_u64()).map(|n| n.max(1) as usize);
            let (start, end) = (line("start_line").unwrap_or(1), line("end_line").unwrap_or(usize::MAX));
            if end < start {
                return Err("end_line is before start_line".into());
            }
            let body: Vec<String> =
                text.lines().enumerate().skip(start - 1).take(end - start + 1).map(|(i, l)| format!("{:>5} {l}", i + 1)).collect();
            Ok(format!("{path}\n{}", body.join("\n")))
        }
        "list_dir" => {
            let path = agent_path(str_arg(args, "path")?)?;
            let dir = if path.is_empty() { root.to_path_buf() } else { projects::resolve_inside(root, path).map_err(|e| e.to_string())? };
            let mut entries: Vec<String> = std::fs::read_dir(&dir)
                .map_err(|e| format!("cannot list \"{path}\": {}", e.kind()))?
                .flatten()
                .filter(|e| e.file_name() != ".git")
                .map(|e| {
                    let kind = match e.file_type() {
                        Ok(t) if t.is_symlink() => "@",
                        Ok(t) if t.is_dir() => "/",
                        _ => "",
                    };
                    format!("{}{kind}", e.file_name().to_string_lossy())
                })
                .collect();
            entries.sort();
            let total = entries.len();
            entries.truncate(LIST_ENTRIES);
            let more = if total > LIST_ENTRIES { format!("\n… {} more", total - LIST_ENTRIES) } else { String::new() };
            Ok(format!("{}{more}", entries.join("\n")))
        }
        "search" => {
            let query = str_arg(args, "query")?.trim().to_lowercase();
            if query.len() < 2 {
                return Err("query must be at least 2 characters".into());
            }
            let paths = intel::indexed_paths(&state.db.conn(), project_id).map_err(|e| e.to_string())?;
            let (mut out, mut read) = (vec![], 0u64);
            for (path, _) in paths {
                if out.len() >= SEARCH_MATCHES || read > SEARCH_READ_LIMIT {
                    break;
                }
                let Ok(text) = files.read_text(Path::new(&path), crate::projects::MAX_TEXT_BYTES) else { continue };
                read += text.len() as u64;
                for (i, l) in text.lines().enumerate() {
                    if l.to_lowercase().contains(&query) {
                        out.push(format!("{path}:{}: {}", i + 1, l.trim().chars().take(200).collect::<String>()));
                        if out.len() >= SEARCH_MATCHES {
                            break;
                        }
                    }
                }
            }
            Ok(if out.is_empty() { "No matches in indexed files.".into() } else { out.join("\n") })
        }
        "find_symbol" => {
            let name = str_arg(args, "name")?;
            let hits = intel::symbols_query(&state.db.conn(), Some(project_id), name, None, 30).map_err(|e| e.to_string())?;
            Ok(if hits.is_empty() {
                "No symbols with that name in the index.".into()
            } else {
                hits.iter().map(|h| format!("{}:{} {} {} — {}", h.path, h.line, h.kind, h.name, h.signature)).collect::<Vec<_>>().join("\n")
            })
        }
        "git_status" => crate::git::git(root, &["status", "--porcelain=v1", "--branch"]).map_err(|e| e.to_string()),
        _ => unreachable!("checked above"),
    }
}

/// A short audit line for a call: tool name and its arguments (paths and queries only).
pub fn describe(call: &ToolCall) -> String {
    match &call.args {
        Ok(a) => format!("{}({})", call.name, crate::ai::redact(&a.to_string(), None)),
        Err(e) => format!("{}(<{e}>)", call.name),
    }
}
