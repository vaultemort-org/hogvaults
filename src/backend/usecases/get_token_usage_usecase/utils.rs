use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

pub(super) const EVENTS_PER_TOKEN: usize = 50;

#[derive(Debug, Serialize)]
pub(super) struct UsageEvent {
    time: String,
    operation: String,
    path: String,
    pub(super) outcome: &'static str,
}

#[derive(Default, Serialize)]
pub(super) struct TokenUsage {
    pub(super) last_used: Option<String>,
    pub(super) events: Vec<UsageEvent>,
    pub(super) has_more: bool,
}

#[derive(Serialize)]
pub(crate) struct UsageResponse {
    pub(super) tokens: HashMap<String, TokenUsage>,
    pub(super) scan_truncated: bool,
    oldest_scanned_at: Option<String>,
    event_limit: usize,
}

pub(super) fn scan_audit_log(
    bytes: &[u8],
    truncated: bool,
    accessors_by_hash: &HashMap<String, String>,
) -> UsageResponse {
    let mut result = UsageResponse {
        tokens: accessors_by_hash
            .values()
            .map(|accessor| (accessor.clone(), TokenUsage::default()))
            .collect(),
        scan_truncated: truncated,
        oldest_scanned_at: None,
        event_limit: EVENTS_PER_TOKEN,
    };

    let mut records = bytes.split(|byte| *byte == b'\n');
    if truncated {
        // The scan starts mid-file, so the first line is likely a partial record.
        records.next();
    }

    for line in records.rev() {
        let Ok(record) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if record["type"] != "response" {
            continue;
        }
        let Some(time) = record["time"].as_str() else {
            continue;
        };
        let time: String = time.chars().take(64).collect();
        result.oldest_scanned_at = Some(time.clone());

        // Match the caller, not response.auth (which can describe a newly issued token).
        let request = &record["request"];
        let Some(accessor_hash) = request["client_token_accessor"].as_str() else {
            continue;
        };

        let Some(accessor) = accessors_by_hash.get(accessor_hash) else {
            continue;
        };

        let usage = result.tokens.get_mut(accessor).unwrap();
        if usage.last_used.is_none() {
            usage.last_used = Some(time.clone());
        }

        if usage.events.len() == EVENTS_PER_TOKEN {
            usage.has_more = true;
            continue;
        }

        let outcome = match record["error"].as_str() {
            Some(message) if message.contains("permission denied") => "denied",
            Some(message) if !message.is_empty() => "error",
            _ => "success",
        };
        let operation = request["operation"].as_str().unwrap_or("unknown");
        let path = request["path"].as_str().unwrap_or("");

        usage.events.push(UsageEvent {
            time,
            operation: operation.chars().take(32).collect(),
            path: path.chars().take(512).collect(),
            outcome,
        });
    }

    result
}
