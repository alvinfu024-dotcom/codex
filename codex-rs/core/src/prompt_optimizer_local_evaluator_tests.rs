use super::*;
use crate::prompt_optimizer::PromptOptimizerScore;
use codex_protocol::ThreadId;
use pretty_assertions::assert_eq;

#[test]
fn parse_local_evaluator_response_extracts_json_content() {
    let body = json!({
        "choices": [{
            "message": {
                "content": "{\"score\":1.2,\"clarity\":0.8,\"reasons\":[\"clear\"],\"suggestions\":[\"add tests\"]}"
            }
        }]
    });

    let analysis = parse_local_evaluator_response(&body.to_string()).unwrap();

    assert_eq!(
        analysis,
        LocalEvaluatorAnalysis {
            score: 1.0,
            clarity: Some(0.8),
            specificity: None,
            context_quality: None,
            actionability: None,
            followup_risk: None,
            reasons: vec!["clear".to_string()],
            suggestions: vec!["add tests".to_string()],
            rewritten_prompt: None,
        }
    );
}

#[test]
fn local_evaluator_score_payload_targets_llm_score() {
    let snapshot = PromptOptimizerTurnSnapshot {
        thread_id: ThreadId::new(),
        turn_id: "turn-1".to_string(),
        model: "mock-model".to_string(),
        provider: "mock-provider".to_string(),
        duration_ms: Some(123),
        error_message: None,
        input: Some("input".to_string()),
        output: Some("output".to_string()),
        score: PromptOptimizerScore {
            total: 80,
            clarity: 80,
            specificity: 80,
            context_quality: 80,
            actionability: 80,
            followup_risk: 20,
            reasons: vec!["rule reason".to_string()],
        },
    };
    let analysis = LocalEvaluatorAnalysis {
        score: 0.75,
        clarity: None,
        specificity: None,
        context_quality: None,
        actionability: None,
        followup_risk: None,
        reasons: vec!["llm reason".to_string()],
        suggestions: vec!["llm suggestion".to_string()],
        rewritten_prompt: Some("better prompt".to_string()),
    };

    let payload = local_evaluator_score_payload(&snapshot, "trace-id", &analysis);

    assert_eq!(payload["traceId"], "trace-id");
    assert_eq!(payload["observationId"], langfuse_span_id(&snapshot));
    assert_eq!(payload["name"], "prompt_quality_llm");
    assert_eq!(payload["value"], 0.75);
    assert_eq!(payload["dataType"], "NUMERIC");
    assert!(
        payload["comment"]
            .as_str()
            .expect("comment should be a string")
            .contains("better prompt")
    );
}
