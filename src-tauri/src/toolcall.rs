//! Provider-independent tool calling.
//!
//! The agent engine works with [`ToolSpec`], [`ToolCall`] and [`Turn`]; this module translates
//! them to and from each provider's wire format and sends one request. It never executes a tool:
//! the caller checks permissions and runs tools inside NEXUS, so a model can only ask.
//!
//! Wire formats:
//! - `openai` (OpenAI, xAI, Gemini's OpenAI-compatible endpoint, llama.cpp, LM Studio and other
//!   compatible servers): `tools: [{type: "function", function: {name, description, parameters}}]`;
//!   replies carry `message.tool_calls[{id, function: {name, arguments}}]` with `arguments` as a
//!   JSON string; results go back as `{role: "tool", tool_call_id, content}`.
//! - `anthropic`: `tools: [{name, description, input_schema}]`; replies carry `tool_use` content
//!   blocks; results go back as `tool_result` blocks in a user message.
//! - Ollama's own API is not translated here; callers fall back to plain JSON replies.

use crate::ai::{self, Provider};
use crate::error::Result;
use crate::{db, AppState};
use rusqlite::params;
use serde_json::{json, Value};

const ANTHROPIC_MAX_TOKENS: u32 = 16_000;

/// A tool the model may request.
#[derive(Clone, Debug)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON Schema for the arguments object.
    pub schema: Value,
}

/// One requested call, normalised. `args` is an error when the provider sent arguments that are
/// not a JSON object; the caller reports that back to the model instead of running anything.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: std::result::Result<Value, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolResult {
    pub id: String,
    pub name: String,
    pub content: String,
    pub is_error: bool,
}

/// The conversation after the system prompt.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    User(String),
    Assistant { text: String, calls: Vec<ToolCall> },
    Results(Vec<ToolResult>),
}

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub text: String,
    /// Empty when the model answered without asking for tools.
    pub calls: Vec<ToolCall>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

/// The wire format a provider kind uses for tool calling, if NEXUS translates it.
pub fn wire(kind: &str) -> Option<&'static str> {
    match kind {
        "anthropic" => Some("anthropic"),
        "openai" | "llamacpp" | "xai" | "gemini" => Some("openai"),
        _ => None,
    }
}

fn parse_args(raw: &Value) -> std::result::Result<Value, String> {
    let parsed = match raw {
        Value::String(s) if s.trim().is_empty() => Ok(json!({})),
        Value::String(s) => serde_json::from_str::<Value>(s).map_err(|e| format!("arguments are not valid JSON: {e}")),
        Value::Null => Ok(json!({})),
        other => Ok(other.clone()),
    }?;
    if parsed.is_object() {
        Ok(parsed)
    } else {
        Err("arguments must be a JSON object".into())
    }
}

// ---------------------------------------------------------------- OpenAI-style

pub fn openai_body(model: &str, system: &str, turns: &[Turn], tools: &[ToolSpec]) -> Value {
    let mut messages = vec![json!({"role": "system", "content": system})];
    for t in turns {
        match t {
            Turn::User(text) => messages.push(json!({"role": "user", "content": text})),
            Turn::Assistant { text, calls } => {
                let mut m = json!({"role": "assistant", "content": text});
                if !calls.is_empty() {
                    m["tool_calls"] = calls
                        .iter()
                        .map(|c| {
                            let args = c.args.as_ref().map(|v| v.to_string()).unwrap_or_else(|_| "{}".into());
                            json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": args}})
                        })
                        .collect();
                }
                messages.push(m);
            }
            Turn::Results(results) => {
                for r in results {
                    messages.push(json!({"role": "tool", "tool_call_id": r.id, "content": r.content}));
                }
            }
        }
    }
    let mut body = json!({"model": model, "messages": messages});
    if !tools.is_empty() {
        body["tools"] = tools
            .iter()
            .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.schema}}))
            .collect();
    }
    body
}

pub fn parse_openai(v: &Value) -> Result<Reply> {
    let message = v.pointer("/choices/0/message").ok_or("The reply has no choices[0].message")?;
    let text = message.get("content").and_then(|c| c.as_str()).unwrap_or_default().to_string();
    let calls = message
        .get("tool_calls")
        .and_then(|c| c.as_array())
        .map(|list| {
            list.iter()
                .enumerate()
                .map(|(i, c)| ToolCall {
                    // Some compatible servers omit ids; a stable one is made up so results can refer to it.
                    id: c
                        .get("id")
                        .and_then(|x| x.as_str())
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .unwrap_or_else(|| format!("call_{i}")),
                    name: c.pointer("/function/name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                    args: parse_args(c.pointer("/function/arguments").unwrap_or(&Value::Null)),
                })
                .collect()
        })
        .unwrap_or_default();
    let u = |k: &str| v.pointer(&format!("/usage/{k}")).and_then(|x| x.as_u64());
    Ok(Reply { text, calls, input_tokens: u("prompt_tokens"), output_tokens: u("completion_tokens") })
}

// ---------------------------------------------------------------- Anthropic

pub fn anthropic_body(model: &str, system: &str, turns: &[Turn], tools: &[ToolSpec]) -> Value {
    let mut messages = vec![];
    for t in turns {
        match t {
            Turn::User(text) => messages.push(json!({"role": "user", "content": text})),
            Turn::Assistant { text, calls } => {
                let mut blocks = vec![];
                if !text.is_empty() {
                    blocks.push(json!({"type": "text", "text": text}));
                }
                for c in calls {
                    let input = c.args.clone().unwrap_or_else(|_| json!({}));
                    blocks.push(json!({"type": "tool_use", "id": c.id, "name": c.name, "input": input}));
                }
                messages.push(json!({"role": "assistant", "content": blocks}));
            }
            Turn::Results(results) => {
                let blocks: Vec<Value> = results
                    .iter()
                    .map(|r| json!({"type": "tool_result", "tool_use_id": r.id, "content": r.content, "is_error": r.is_error}))
                    .collect();
                messages.push(json!({"role": "user", "content": blocks}));
            }
        }
    }
    let mut body = json!({"model": model, "max_tokens": ANTHROPIC_MAX_TOKENS, "system": system, "messages": messages});
    if !tools.is_empty() {
        body["tools"] = tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.schema})).collect();
    }
    body
}

pub fn parse_anthropic(v: &Value) -> Result<Reply> {
    if v.get("stop_reason").and_then(|r| r.as_str()) == Some("refusal") {
        return Err("The model declined this request (stop reason: refusal).".into());
    }
    let blocks = v.get("content").and_then(|c| c.as_array()).ok_or("The reply has no content blocks")?;
    let mut text = String::new();
    let mut calls = vec![];
    for (i, b) in blocks.iter().enumerate() {
        match b.get("type").and_then(|t| t.as_str()) {
            Some("text") => text.push_str(b.get("text").and_then(|t| t.as_str()).unwrap_or_default()),
            Some("tool_use") => calls.push(ToolCall {
                id: b.get("id").and_then(|x| x.as_str()).map(String::from).unwrap_or_else(|| format!("call_{i}")),
                name: b.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                args: parse_args(b.get("input").unwrap_or(&Value::Null)),
            }),
            _ => {}
        }
    }
    let u = |k: &str| v.pointer(&format!("/usage/{k}")).and_then(|x| x.as_u64());
    Ok(Reply { text, calls, input_tokens: u("input_tokens"), output_tokens: u("output_tokens") })
}

// ---------------------------------------------------------------- request

/// One request with tools. Returns None when NEXUS does not translate tool calling for this
/// provider kind; the caller then works without tools. The destination must already have been
/// checked by the caller (connection pin and consent).
pub async fn complete(
    state: &AppState,
    p: Provider,
    model: &str,
    system: &str,
    turns: &[Turn],
    tools: &[ToolSpec],
) -> Result<Option<Reply>> {
    let Some(wire) = wire(&p.kind) else { return Ok(None) };
    if model.trim().is_empty() {
        return Err("Choose a model first".into());
    }
    let reply = if wire == "anthropic" {
        let body = anthropic_body(model, system, turns, tools);
        let v = ai::send_json(ai::authed(&p, state.http.post(format!("{}/v1/messages", p.base_url)).json(&body))?).await?;
        parse_anthropic(&v)?
    } else {
        let body = openai_body(model, system, turns, tools);
        let v = ai::send_json(ai::authed(&p, state.http.post(format!("{}/chat/completions", ai::openai_base(&p))).json(&body))?).await?;
        parse_openai(&v)?
    };
    state.db.conn().execute(
        "INSERT INTO ai_usage (at, provider_id, model, input_tokens, output_tokens) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![db::now(), p.id, model, reply.input_tokens.unwrap_or(0) as i64, reply.output_tokens.unwrap_or(0) as i64],
    )?;
    Ok(Some(reply))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> Vec<ToolSpec> {
        vec![ToolSpec {
            name: "read_file",
            description: "Read",
            schema: json!({"type": "object", "properties": {"path": {"type": "string"}}}),
        }]
    }

    fn convo() -> Vec<Turn> {
        vec![
            Turn::User("task".into()),
            Turn::Assistant {
                text: "Looking.".into(),
                calls: vec![ToolCall { id: "c1".into(), name: "read_file".into(), args: Ok(json!({"path": "a.rs"})) }],
            },
            Turn::Results(vec![ToolResult { id: "c1".into(), name: "read_file".into(), content: "fn a() {}".into(), is_error: false }]),
        ]
    }

    #[test]
    fn openai_requests_and_replies_round_trip() {
        let body = openai_body("m", "sys", &convo(), &spec());
        assert_eq!(body["messages"][0], json!({"role": "system", "content": "sys"}));
        assert_eq!(body["messages"][2]["tool_calls"][0]["function"]["arguments"], json!("{\"path\":\"a.rs\"}"));
        assert_eq!(body["messages"][3], json!({"role": "tool", "tool_call_id": "c1", "content": "fn a() {}"}));
        assert_eq!(body["tools"][0]["function"]["name"], json!("read_file"));
        assert!(openai_body("m", "s", &[], &[]).get("tools").is_none(), "no tools key without tools");

        let reply = parse_openai(&json!({"choices": [{"message": {"content": null, "tool_calls": [
            {"id": "x", "type": "function", "function": {"name": "read_file", "arguments": "{\"path\": \"b.rs\"}"}},
            {"type": "function", "function": {"name": "read_file", "arguments": "{not json"}},
            {"id": "z", "function": {"name": "list_dir", "arguments": "[1]"}},
            {"id": "e", "function": {"name": "git_status", "arguments": ""}}
        ]}}], "usage": {"prompt_tokens": 5, "completion_tokens": 2}}))
        .unwrap();
        assert_eq!(reply.calls[0].args, Ok(json!({"path": "b.rs"})));
        assert_eq!(reply.calls[1].id, "call_1", "missing ids are filled in");
        assert!(reply.calls[1].args.as_ref().unwrap_err().contains("not valid JSON"));
        assert!(reply.calls[2].args.as_ref().unwrap_err().contains("JSON object"));
        assert_eq!(reply.calls[3].args, Ok(json!({})), "empty arguments mean no arguments");
        assert_eq!((reply.input_tokens, reply.output_tokens), (Some(5), Some(2)));
        assert!(parse_openai(&json!({"error": "x"})).is_err());
    }

    #[test]
    fn anthropic_requests_and_replies_round_trip() {
        let body = anthropic_body("claude", "sys", &convo(), &spec());
        assert_eq!(body["system"], json!("sys"));
        assert_eq!(
            body["messages"][1]["content"][1],
            json!({"type": "tool_use", "id": "c1", "name": "read_file", "input": {"path": "a.rs"}})
        );
        assert_eq!(body["messages"][2]["content"][0]["tool_use_id"], json!("c1"));
        assert_eq!(body["tools"][0]["input_schema"]["type"], json!("object"));

        let reply = parse_anthropic(&json!({"content": [
            {"type": "text", "text": "Let me read."},
            {"type": "tool_use", "id": "t1", "name": "read_file", "input": {"path": "c.rs"}},
            {"type": "tool_use", "id": "t2", "name": "read_file", "input": "oops"}
        ], "stop_reason": "tool_use", "usage": {"input_tokens": 9, "output_tokens": 4}}))
        .unwrap();
        assert_eq!(reply.text, "Let me read.");
        assert_eq!(reply.calls[0].args, Ok(json!({"path": "c.rs"})));
        assert!(reply.calls[1].args.is_err());
        assert!(parse_anthropic(&json!({"stop_reason": "refusal", "content": []})).unwrap_err().to_string().contains("refusal"));
    }

    #[test]
    fn only_translated_kinds_offer_tools() {
        for kind in ["openai", "xai", "gemini", "llamacpp", "anthropic"] {
            assert!(wire(kind).is_some(), "{kind}");
        }
        assert!(wire("ollama").is_none());
    }
}

/// Opt-in live check against a local OpenAI-compatible server with a tool-capable model, e.g.
/// `NEXUS_LIVE_TOOLS_URL=http://127.0.0.1:11434/v1 NEXUS_LIVE_TOOLS_MODEL=<model>
/// cargo test --lib toolcall::live -- --ignored --nocapture`. Never runs in CI.
#[cfg(test)]
mod live {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn a_local_model_requests_a_tool_and_uses_its_result() {
        let (Ok(url), Ok(model)) = (std::env::var("NEXUS_LIVE_TOOLS_URL"), std::env::var("NEXUS_LIVE_TOOLS_MODEL")) else {
            eprintln!("set NEXUS_LIVE_TOOLS_URL and NEXUS_LIVE_TOOLS_MODEL");
            return;
        };
        let state = AppState::for_tests();
        state
            .db
            .conn()
            .execute("INSERT INTO providers (id, name, kind, base_url, has_key, created_at, enabled) VALUES ('live', 'live', 'openai', ?1, 0, '', 1)", [&url])
            .unwrap();
        let p = ai::get_provider(&state, "live").unwrap();
        let tools = vec![ToolSpec {
            name: "read_file",
            description: "Read a text file in the project.",
            schema: json!({"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]}),
        }];
        let system = "You inspect a code project only through tools. Answer in one short sentence.";
        let mut turns = vec![Turn::User("What does the function in src/greet.rs return? Read the file first.".into())];
        let first = complete(&state, p.clone(), &model, system, &turns, &tools).await.unwrap().unwrap();
        eprintln!("first reply: text={:?} calls={:?}", first.text, first.calls);
        let call = first.calls.first().expect("the model asked for a tool").clone();
        assert_eq!(call.name, "read_file");
        turns.push(Turn::Assistant { text: first.text, calls: first.calls.clone() });
        turns.push(Turn::Results(vec![ToolResult {
            id: call.id,
            name: call.name,
            content: "src/greet.rs\n    1 pub fn greet() -> &'static str {\n    2     \"Hello from the tool\"\n    3 }".into(),
            is_error: false,
        }]));
        let second = complete(&state, p, &model, system, &turns, &tools).await.unwrap().unwrap();
        eprintln!("second reply: text={:?} calls={:?}", second.text, second.calls);
        assert!(second.text.contains("Hello from the tool"), "the answer uses the tool result");
        let _ = std::fs::remove_dir_all(&state.data_dir);
    }
}
