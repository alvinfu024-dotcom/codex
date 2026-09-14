use super::*;
use crate::config::PromptOptimizerConfig;
use crate::prompt_optimizer::PromptOptimizerScore;
use codex_protocol::ThreadId;
use pretty_assertions::assert_eq;
use tempfile::TempDir;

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

fn sample_snapshot(model: &str) -> PromptOptimizerTurnSnapshot {
    PromptOptimizerTurnSnapshot {
        thread_id: ThreadId::new(),
        turn_id: "turn-1".to_string(),
        model: model.to_string(),
        provider: "OpenAI".to_string(),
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
    }
}

#[test]
fn resolved_evaluator_model_stays_empty_when_unspecified() {
    let mut config = PromptOptimizerConfig::default().local_evaluator;
    config.enabled = true;

    assert_eq!(resolved_evaluator_model(&config), "");
}

#[test]
fn resolve_evaluator_target_uses_session_responses_when_base_url_is_empty() {
    let snapshot = sample_snapshot("gpt-5.6-sol");
    let mut config = PromptOptimizerConfig::default().local_evaluator;
    config.enabled = true;
    let runtime = EvaluatorRuntime {
        http_client_factory: HttpClientFactory::new(
            codex_http_client::OutboundProxyPolicy::ReqwestDefault,
        ),
        auth_manager: None,
        session_provider_base_url: Some("https://ai.example.com:8090".to_string()),
    };

    let target = resolve_evaluator_target(&config, &snapshot, &runtime).unwrap();

    assert_eq!(target.model, "");
    assert_eq!(target.protocol, EvaluatorProtocol::Responses);
    assert_eq!(target.url, "https://ai.example.com:8090/responses");
}

#[test]
fn parse_local_evaluator_response_reads_responses_output_text() {
    let body = json!({
        "output_text": "{\"score\":0.64,\"reasons\":[\"need files\"]}"
    });

    let analysis = parse_local_evaluator_response(&body.to_string()).unwrap();

    assert_eq!(analysis.score, 0.64);
    assert_eq!(analysis.reasons, vec!["need files".to_string()]);
}

#[test]
fn local_evaluator_request_omits_model_when_unspecified() {
    let snapshot = sample_snapshot("gpt-5.6-sol");
    let mut config = PromptOptimizerConfig::default().local_evaluator;
    config.enabled = true;
    let request = local_evaluator_request(&config, &snapshot);
    assert!(request.get("model").is_none());
    assert_eq!(request["messages"][0]["role"], "system");
}

#[test]
fn responses_request_omits_model_when_unspecified() {
    let body = responses_request("", "score this prompt");
    assert!(body.get("model").is_none());
    assert_eq!(body["stream"], false);
    assert_eq!(body["input"], "score this prompt");
}

#[test]
fn local_evaluator_request_includes_configured_model() {
    let snapshot = sample_snapshot("session-model");
    let mut config = PromptOptimizerConfig::default().local_evaluator;
    config.model = "explicit-judge".to_string();
    let request = local_evaluator_request(&config, &snapshot);
    assert_eq!(request["model"], "explicit-judge");
}

#[test]
fn resolve_evaluator_target_uses_remote_responses_for_gpt_url() {
    let snapshot = sample_snapshot("session-model");
    let mut config = PromptOptimizerConfig::default().local_evaluator;
    config.enabled = true;
    config.base_url = "https://ai.shiningspace.com:8090".to_string();
    let runtime = EvaluatorRuntime {
        http_client_factory: HttpClientFactory::new(
            codex_http_client::OutboundProxyPolicy::ReqwestDefault,
        ),
        auth_manager: None,
        session_provider_base_url: Some("https://unused.example".to_string()),
    };

    let target = resolve_evaluator_target(&config, &snapshot, &runtime).unwrap();

    assert_eq!(target.protocol, EvaluatorProtocol::Responses);
    assert_eq!(target.url, "https://ai.shiningspace.com:8090/responses");
    assert_eq!(target.model, "");
}

#[test]
fn resolve_evaluator_target_uses_chat_completions_for_loopback() {
    let snapshot = sample_snapshot("session-model");
    let mut config = PromptOptimizerConfig::default().local_evaluator;
    config.enabled = true;
    config.base_url = "http://127.0.0.1:4000/v1".to_string();
    let runtime = EvaluatorRuntime {
        http_client_factory: HttpClientFactory::new(
            codex_http_client::OutboundProxyPolicy::ReqwestDefault,
        ),
        auth_manager: None,
        session_provider_base_url: None,
    };

    let target = resolve_evaluator_target(&config, &snapshot, &runtime).unwrap();

    assert_eq!(target.protocol, EvaluatorProtocol::ChatCompletions);
    assert_eq!(target.url, "http://127.0.0.1:4000/v1/chat/completions");
}

#[test]
fn auth_headers_from_codex_home_reads_openai_api_key() {
    let home = TempDir::new().expect("temp auth home");
    std::fs::write(
        home.path().join("auth.json"),
        r#"{"OPENAI_API_KEY":"test-evaluator-key","auth_mode":"apikey"}"#,
    )
    .expect("write auth.json");

    let headers = auth_headers_from_codex_home(home.path());
    let value = headers
        .get(http::header::AUTHORIZATION)
        .expect("authorization header")
        .to_str()
        .expect("header str");
    assert_eq!(value, "Bearer test-evaluator-key");
}

fn authorization_value(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
}

#[test]
fn evaluator_auth_prefers_explicit_key_over_session() {
    let selected = select_evaluator_auth_headers(
        Some("explicit-key"),
        bearer_auth_headers("session-key"),
        bearer_auth_headers("fallback-key"),
    );

    assert_eq!(authorization_value(&selected), Some("Bearer explicit-key"));
}

#[test]
fn evaluator_auth_reuses_main_session_before_gpt_home_fallback() {
    let selected = select_evaluator_auth_headers(
        None,
        bearer_auth_headers("session-key"),
        bearer_auth_headers("fallback-key"),
    );

    assert_eq!(authorization_value(&selected), Some("Bearer session-key"));
}

#[test]
fn evaluator_auth_falls_back_when_session_has_no_credentials() {
    let selected = select_evaluator_auth_headers(
        Some("  "),
        HeaderMap::new(),
        bearer_auth_headers("fallback-key"),
    );

    assert_eq!(authorization_value(&selected), Some("Bearer fallback-key"));
}
