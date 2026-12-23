use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::env;

pub const BASE_URL: &str = "https://api.infrai.cc/v1";
pub const SESSION_REVOKE_CAPABILITY: &str = "infrai.auth.session.revoke";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeletionError {
    MissingApiKey,
    EmptySessionList,
    BusinessRejected(String),
    Transport(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentEvent {
    pub user_id: String,
    pub amount_cents: u64,
    pub event_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletionReceipt {
    pub user_id: String,
    pub sessions_revoked: usize,
    pub credential_revoked: bool,
    pub audit_event: PaymentEvent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestPlan {
    pub method: &'static str,
    pub url: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub ok: bool,
    pub error: Option<String>,
}

pub fn parse_envelope(
    ok: bool,
    error: Option<&str>,
    status: u16,
) -> Result<Envelope, DeletionError> {
    let envelope = Envelope {
        ok,
        error: error.map(str::to_owned),
    };
    if !envelope.ok {
        return Err(DeletionError::BusinessRejected(format!(
            "{}: {:?}",
            status, envelope.error
        )));
    }
    Ok(envelope)
}

pub fn deletion_plan(user_id: &str, session_ids: &[&str], credential_id: &str) -> Vec<RequestPlan> {
    let mut plan = Vec::with_capacity(session_ids.len() + 2);
    plan.push(RequestPlan {
        method: "GET",
        url: format!("{BASE_URL}/auth/session/list_for_user/{user_id}"),
        body: String::new(),
    });
    for session_id in session_ids {
        plan.push(RequestPlan {
            method: "POST",
            url: format!("{BASE_URL}/auth/session/revoke/{session_id}"),
            body: format!(r#"{{"session_id":"{session_id}"}}"#),
        });
    }
    plan.push(RequestPlan {
        method: "DELETE",
        url: format!("{BASE_URL}/account/keys/revoke/{credential_id}"),
        body: String::new(),
    });
    let _ = user_id;
    plan
}

pub async fn delete_account(
    user_id: &str,
    session_ids: &[&str],
    credential_id: &str,
) -> Result<DeletionReceipt, DeletionError> {
    let api_key = env::var("INFRAI_API_KEY").map_err(|_| DeletionError::MissingApiKey)?;
    let client = Client::new();
    let authorization = format!("Bearer {api_key}");
    let list = client
        .get(format!("{BASE_URL}/auth/session/list_for_user/{user_id}"))
        .header("authorization", &authorization)
        .send()
        .map_err(|error| DeletionError::Transport(error.to_string()))?;
    let list_status = list.status().as_u16();
    let list_body: Value = list
        .json()
        .map_err(|error| DeletionError::Transport(error.to_string()))?;
    ensure_ok(&list_body, list_status)?;
    let listed_session_ids = session_ids_from_list(&list_body)?;

    for session_id in &listed_session_ids {
        let response = client
            .post(format!("{BASE_URL}/auth/session/revoke/{session_id}"))
            .header("authorization", &authorization)
            .json(&json!({ "session_id": session_id }))
            .send()
            .map_err(|error| DeletionError::Transport(error.to_string()))?;
        let status = response.status().as_u16();
        let body: Value = response
            .json()
            .map_err(|error| DeletionError::Transport(error.to_string()))?;
        ensure_ok(&body, status)?;
    }
    let response = client
        .delete(format!("{BASE_URL}/account/keys/revoke/{credential_id}"))
        .header("authorization", &authorization)
        .send()
        .map_err(|error| DeletionError::Transport(error.to_string()))?;
    let status = response.status().as_u16();
    let body: Value = response
        .json()
        .map_err(|error| DeletionError::Transport(error.to_string()))?;
    ensure_ok(&body, status)?;

    Ok(DeletionReceipt {
        user_id: user_id.to_owned(),
        sessions_revoked: listed_session_ids.len(),
        credential_revoked: true,
        audit_event: PaymentEvent {
            user_id: user_id.to_owned(),
            amount_cents: 0,
            event_type: "account_deleted".to_owned(),
        },
    })
}

fn session_ids_from_list(body: &Value) -> Result<Vec<String>, DeletionError> {
    let sessions = body
        .get("data")
        .and_then(|data| data.get("sessions").or(Some(data)))
        .and_then(Value::as_array)
        .ok_or(DeletionError::EmptySessionList)?;
    let ids = sessions
        .iter()
        .filter_map(|session| {
            session
                .get("session_id")
                .or_else(|| session.get("id"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect::<Vec<_>>();
    if ids.is_empty() {
        return Err(DeletionError::EmptySessionList);
    }
    Ok(ids)
}

fn ensure_ok(body: &Value, status: u16) -> Result<(), DeletionError> {
    let ok = body.get("ok").and_then(Value::as_bool).unwrap_or(false);
    let error = body.get("error").and_then(Value::as_str);
    parse_envelope(ok && (200..300).contains(&status), error, status)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletion_requires_sessions_before_revoking_credential() {
        let plan = deletion_plan("u-17", &["s-1", "s-2"], "key-temporary");
        assert_eq!(plan.len(), 4);
        assert_eq!(plan[0].method, "GET");
        assert!(plan[0].url.ends_with("/auth/session/list_for_user/u-17"));
        assert_eq!(plan[1].method, "POST");
        assert!(plan[1].body.contains("session_id"));
        assert_eq!(plan[3].method, "DELETE");
        assert!(plan[3].body.is_empty());
        assert!(plan[3].url.ends_with("/account/keys/revoke/key-temporary"));
    }

    #[test]
    fn session_ids_come_from_list_response() {
        let body = json!({
            "ok": true,
            "data": { "sessions": [{"id": "listed-1"}, {"session_id": "listed-2"}] }
        });
        assert_eq!(
            session_ids_from_list(&body).unwrap(),
            ["listed-1", "listed-2"]
        );
    }
}
