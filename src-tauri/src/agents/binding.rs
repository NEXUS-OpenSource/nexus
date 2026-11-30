//! The connection an agent run is pinned to.
//!
//! A run records, when it is created, the provider id, the model, the endpoint kind and URL, and
//! whether the user agreed to send project code to that endpoint when it is not on this machine.
//! No credential is copied: API keys stay in the system's secure storage and are read for each
//! request, so a rotated key for the same endpoint keeps working.
//!
//! Before every model attempt the live provider is compared with the pin. If the connection was
//! removed, disabled, or now points at a different endpoint or protocol, the run stops at once
//! with an explanation instead of sending code somewhere the user did not choose for this task,
//! and retries never switch endpoints. Moving a run to new settings is an explicit, logged
//! [`rebind`]. New runs always pin whatever the connection says when they are created.

use crate::ai::{self, ChatMessage, ModelClient, ModelFuture, Provider};
use crate::error::{AppError, Result};
use crate::AppState;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub provider_id: String,
    pub model: String,
    pub kind: String,
    pub url: String,
    pub remote_ok: bool,
}

impl Binding {
    /// The pin for a provider as it is now, with the given model and consent.
    pub fn of(p: &Provider, model: String, remote_ok: bool) -> Binding {
        Binding { provider_id: p.id.clone(), model, kind: p.kind.clone(), url: p.base_url.clone(), remote_ok: remote_ok && !p.local }
    }

    /// Human description used in logs and messages. URLs are redacted: connections saved by
    /// early versions were not normalised and could carry credentials or tokens in the URL.
    pub fn describe(&self) -> String {
        format!("{} at {} ({}, model {})", self.provider_id, shown(&self.url), self.kind, self.model)
    }
}

/// provider_id, model, endpoint_kind, endpoint_url, remote_ok as stored.
type PinRow = (String, Option<String>, Option<String>, Option<String>, i64);

/// A URL as it may appear in logs, errors and the UI.
fn shown(url: &str) -> String {
    ai::redact(url, None)
}

/// The stored pin of a run, or None for a run created before pins existed.
pub fn load(conn: &Connection, run_id: &str) -> Result<Option<Binding>> {
    let row: Option<PinRow> = conn
        .query_row("SELECT provider_id, model, endpoint_kind, endpoint_url, remote_ok FROM agent_runs WHERE id = ?1", [run_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .optional()?;
    let Some((provider_id, model, kind, url, remote_ok)) = row else { return Err("Agent task not found".into()) };
    Ok(match (model, kind, url) {
        (Some(model), Some(kind), Some(url)) => Some(Binding { provider_id, model, kind, url, remote_ok: remote_ok != 0 }),
        _ => None,
    })
}

pub fn store(conn: &Connection, run_id: &str, b: &Binding) -> Result<()> {
    conn.execute(
        "UPDATE agent_runs SET provider_id = ?2, model = ?3, endpoint_kind = ?4, endpoint_url = ?5, remote_ok = ?6 WHERE id = ?1",
        params![run_id, b.provider_id, b.model, b.kind, b.url, b.remote_ok as i64],
    )?;
    Ok(())
}

/// The live provider, if it still matches the pin exactly. Every refusal says what changed and
/// how to continue.
pub fn check(conn: &Connection, b: &Binding) -> Result<Provider> {
    let Some(p) = ai::find_provider(conn, &b.provider_id)? else {
        return Err(AppError::Msg(format!(
            "The connection this task was created with ({}) was removed. Choose a connection for the task with \
             “Change connection”, then resume.",
            shown(&b.url)
        )));
    };
    if !p.enabled {
        return Err(AppError::Msg(format!("The connection “{}” is disabled. Enable it in Model Lab → Providers, then resume.", p.name)));
    }
    if p.kind != b.kind || p.base_url != b.url {
        return Err(AppError::Msg(format!(
            "The connection “{}” was changed while this task was in progress: it now points to {} ({}), but the task was \
             started against {} ({}). A task never switches endpoints on its own. Use “Change connection” to continue \
             with the new settings, then resume.",
            p.name,
            shown(&p.base_url),
            p.kind,
            shown(&b.url),
            b.kind
        )));
    }
    if !p.local && !b.remote_ok {
        return Err(AppError::Msg(format!(
            "“{}” is not on this machine, and this task has no permission to send project code to it. Use “Change \
             connection” and confirm, then resume.",
            p.name
        )));
    }
    Ok(p)
}

/// A model client that only ever talks to the pinned endpoint with the pinned model.
pub struct BoundClient {
    pub binding: Binding,
}

impl ModelClient for BoundClient {
    fn complete<'a>(&'a self, state: &'a AppState, system: String, user: String) -> ModelFuture<'a> {
        Box::pin(async move {
            // Checked again right before sending, so a change between `verify` and here is caught.
            let p = check(&state.db.conn(), &self.binding)?;
            ai::complete_at(
                state,
                p,
                Some(self.binding.model.clone()),
                Some(system),
                vec![ChatMessage { role: "user".into(), content: user }],
            )
            .await
        })
    }

    fn verify(&self, state: &AppState) -> Result<()> {
        check(&state.db.conn(), &self.binding).map(|_| ())
    }

    fn complete_tools<'a>(
        &'a self,
        state: &'a AppState,
        system: String,
        turns: Vec<crate::toolcall::Turn>,
        tools: Vec<crate::toolcall::ToolSpec>,
    ) -> ai::ToolFuture<'a> {
        Box::pin(async move {
            let p = check(&state.db.conn(), &self.binding)?;
            crate::toolcall::complete(state, p, &self.binding.model, &system, &turns, &tools).await
        })
    }
}

/// For a run created before pins existed: pin it to the connection as it is now when that is
/// on this machine; a remote endpoint needs an explicit rebind so code is never sent off the
/// machine without a decision made for this task.
pub fn adopt_legacy(conn: &Connection, run_id: &str, provider_id: &str, model: Option<String>) -> Result<Binding> {
    let p = ai::find_provider(conn, provider_id)?
        .ok_or("The connection this task was created with was removed. Use “Change connection”, then resume.")?;
    let model =
        model.or(p.default_model.clone()).filter(|m| !m.trim().is_empty()).ok_or("This task has no model. Use “Change connection”.")?;
    if !p.local {
        return Err(AppError::Msg(format!(
            "This task was created by an earlier version of NEXUS and “{}” is not on this machine. Confirm the connection \
             with “Change connection”, then resume.",
            p.name
        )));
    }
    let b = Binding::of(&p, model, false);
    store(conn, run_id, &b)?;
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Connections saved by early versions could hold credentials in the URL. They never reach
    /// a log line or an error message, and clean URLs are shown unchanged.
    #[test]
    fn pinned_urls_are_redacted_wherever_they_are_shown() {
        let state = AppState::for_tests();
        let conn = state.db.conn();
        conn.execute(
            "INSERT INTO providers (id, name, kind, base_url, has_key, created_at, enabled)
             VALUES ('old', 'Old', 'openai', 'https://user:hunter2@llm.example.invalid/v1?api-key=topsecret', 0, '', 1)",
            [],
        )
        .unwrap();
        let p = ai::find_provider(&conn, "old").unwrap().unwrap();
        let pin = Binding::of(&p, "m".into(), true);
        let moved = Binding { url: "https://other:pw@x.invalid/v1?token=abc".into(), ..pin.clone() };
        let refusal = check(&conn, &moved).unwrap_err().to_string();
        for text in [pin.describe(), refusal] {
            for secret in ["hunter2", "topsecret", "user:", "pw@", "token=abc"] {
                assert!(!text.contains(secret), "{secret} leaked in: {text}");
            }
        }
        let clean = Binding { url: "http://127.0.0.1:11434/v1".into(), ..pin };
        assert!(clean.describe().contains("http://127.0.0.1:11434/v1"));
        let _ = std::fs::remove_dir_all(&state.data_dir);
    }
}
