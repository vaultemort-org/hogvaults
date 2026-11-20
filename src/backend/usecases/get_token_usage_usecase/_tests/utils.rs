use serde_json::json;
use std::collections::HashMap;

use super::super::utils::{EVENTS_PER_TOKEN, scan_audit_log};

#[test]
fn matches_callers_and_exposes_only_usage_metadata() {
    let accessors_by_hash = HashMap::from([("hmac-target".into(), "accessor".into())]);
    let lines = [
        json!({"type":"request","time":"2026-01-01T01:00:00Z","request":{"client_token_accessor":"hmac-target"}}),
        json!({"type":"response","time":"2026-01-01T01:00:00Z","request":{"client_token_accessor":"hmac-target","operation":"read","path":"apps/data/test","data":{"secret":"hidden"}},"response":{"data":{"secret":"hidden"}}}),
        json!({"type":"response","time":"2026-01-01T02:00:00Z","request":{"client_token_accessor":"hmac-other"},"response":{"auth":{"accessor":"hmac-target"}}}),
        json!({"type":"response","time":"2026-01-01T03:00:00Z","error":"permission denied","request":{"client_token_accessor":"hmac-target","operation":"update","path":"apps/data/test"}}),
    ].map(|record| record.to_string()).join("\n");

    let result = scan_audit_log(lines.as_bytes(), false, &accessors_by_hash);

    let usage = &result.tokens["accessor"];
    assert_eq!(usage.events.len(), 2);
    assert_eq!(usage.last_used.as_deref(), Some("2026-01-01T03:00:00Z"));
    assert_eq!(usage.events[0].outcome, "denied");
    assert_eq!(usage.events[1].outcome, "success");

    let serialized = serde_json::to_string(&result).unwrap();
    assert!(!serialized.contains("hidden"));
    assert!(!serialized.contains("hmac-target"));
}

#[test]
fn bounds_history_and_tolerates_partial_records() {
    let accessors_by_hash = HashMap::from([("hash".into(), "accessor".into())]);
    let record = json!({"type":"response","time":"2026-01-01T00:00:00Z","request":{"client_token_accessor":"hash","operation":"read","path":"apps/data/test"}}).to_string();
    let input = format!("partial\n{}\nunfinished", vec![record; 55].join("\n"));

    let result = scan_audit_log(input.as_bytes(), true, &accessors_by_hash);

    assert!(result.scan_truncated);
    assert_eq!(result.tokens["accessor"].events.len(), EVENTS_PER_TOKEN);
    assert!(result.tokens["accessor"].has_more);
}
