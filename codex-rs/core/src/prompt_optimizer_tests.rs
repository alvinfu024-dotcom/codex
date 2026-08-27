use super::*;
use pretty_assertions::assert_eq;

#[test]
fn score_prompt_marks_vague_input_as_high_followup_risk() {
    let score = score_prompt("帮我看看");

    assert!(score.total < 60, "unexpected score: {score:?}");
    assert!(
        score.followup_risk > 40,
        "unexpected followup risk: {score:?}"
    );
    assert!(
        score
            .reasons
            .iter()
            .any(|reason| reason.contains("explicit goal")),
        "missing goal reason: {score:?}"
    );
}

#[test]
fn score_prompt_rewards_actionable_context() {
    let score = score_prompt(
        "修复 codex-rs/core/src/client.rs 里的 error 日志问题，必须保持默认关闭，并通过 test 验收",
    );

    assert!(score.total >= 70, "unexpected score: {score:?}");
    assert!(
        score.followup_risk <= 30,
        "unexpected followup risk: {score:?}"
    );
}

#[test]
fn capture_text_respects_content_switch() {
    assert_eq!(
        capture_text("secret content", /*capture_content*/ false, true, 100),
        None
    );
}

#[test]
fn capture_text_redacts_and_truncates() {
    assert_eq!(
        capture_text(
            "token=abc123 keep this long text",
            /*capture_content*/ true,
            /*redaction_enabled*/ true,
            /*max_chars*/ 18,
        ),
        Some("token=[REDACTED] k…".to_string()),
    );
}

#[test]
fn langfuse_payloads_contain_v4_trace_and_score_events() {
    let score = score_prompt("修复 file.rs error，并通过 test 验收，必须默认关闭");
    let snapshot = PromptOptimizerTurnSnapshot {
        thread_id: ThreadId::new(),
        turn_id: "turn-1".to_string(),
        model: "mock-model".to_string(),
        provider: "mock-provider".to_string(),
        duration_ms: Some(123),
        error_message: None,
        input: Some("input".to_string()),
        output: Some("output".to_string()),
        score,
    };

    let trace_id = langfuse_trace_id(&snapshot);
    let trace_payload = langfuse_otlp_trace_payload(&snapshot, &trace_id);
    let score_payload = langfuse_score_payload(&snapshot, &trace_id);

    assert_eq!(
        trace_payload["resourceSpans"][0]["scopeSpans"][0]["spans"][0]["name"],
        "codex-generation",
    );
    assert_eq!(
        trace_payload["resourceSpans"][0]["scopeSpans"][0]["spans"][0]["traceId"],
        trace_id,
    );
    assert_eq!(score_payload["traceId"], trace_id);
    assert_eq!(score_payload["observationId"], langfuse_span_id(&snapshot));
    assert_eq!(score_payload["name"], "prompt_quality");
    assert_eq!(score_payload["dataType"], "NUMERIC");
}

#[test]
fn langfuse_response_errors_message_reports_non_empty_errors() {
    let value = json!({
        "successes": [],
        "errors": [{"id": "score-1", "message": "invalid score"}],
    });

    assert_eq!(
        langfuse_response_errors_message(&value),
        Some("{\"id\":\"score-1\",\"message\":\"invalid score\"}".to_string()),
    );
}

#[test]
fn langfuse_response_errors_message_ignores_empty_errors() {
    let value = json!({
        "id": "score-1",
        "errors": [],
    });

    assert_eq!(langfuse_response_errors_message(&value), None);
}
