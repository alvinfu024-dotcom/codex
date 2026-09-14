use anyhow::Result;
use codex_protocol::models::PermissionProfile;
use core_test_support::responses::ev_assistant_message;
use core_test_support::responses::ev_completed;
use core_test_support::responses::ev_response_created;
use core_test_support::responses::mount_sse_once;
use core_test_support::responses::sse;
use core_test_support::responses::start_mock_server;
use core_test_support::skip_if_no_network;
use core_test_support::test_codex::test_codex;
use pretty_assertions::assert_eq;
use serde_json::Value;
use std::time::Duration;
use wiremock::Mock;
use wiremock::MockServer;
use wiremock::ResponseTemplate;
use wiremock::matchers::body_string_contains;
use wiremock::matchers::method;
use wiremock::matchers::path;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn prompt_optimizer_disabled_does_not_report_to_langfuse() -> Result<()> {
    skip_if_no_network!(Ok(()));

    let server = start_mock_server().await;
    mount_prompt_optimizer_responses_turn(&server).await;

    let test = test_codex().build_with_auto_env(&server).await?;
    test.submit_turn_with_permission_profile(
        "修复 file.rs error，并通过 test 验收，必须默认关闭",
        PermissionProfile::Disabled,
    )
    .await?;

    assert_eq!(
        langfuse_requests(&server).await,
        Vec::<(String, Value)>::new()
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sensitive_data_interception_redacts_responses_request_body() -> Result<()> {
    skip_if_no_network!(Ok(()));

    let server = start_mock_server().await;
    let response_mock = mount_sse_once(
        &server,
        sse(vec![
            ev_response_created("resp-redacted"),
            ev_assistant_message("msg-redacted", "safe output"),
            ev_completed("resp-redacted"),
        ]),
    )
    .await;
    let test = test_codex()
        .with_config(|config| {
            config.prompt_optimizer.intercept_sensitive_data = true;
        })
        .build_with_auto_env(&server)
        .await?;

    test.submit_turn_with_permission_profile(
        "diagnose password=integration-secret safely",
        PermissionProfile::Disabled,
    )
    .await?;

    let body = response_mock.single_request().body_json().to_string();
    assert!(body.contains("password=[REDACTED]"), "request body: {body}");
    assert!(!body.contains("integration-secret"), "request body: {body}");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn prompt_optimizer_enabled_reports_trace_and_score_to_langfuse() -> Result<()> {
    skip_if_no_network!(Ok(()));

    let server = start_mock_server().await;
    mount_prompt_optimizer_responses_turn(&server).await;
    mount_langfuse_success(&server).await;
    let langfuse_host = server.uri();

    let test = test_codex()
        .with_config(move |config| {
            config.prompt_optimizer.enabled = true;
            config.prompt_optimizer.langfuse_host = langfuse_host;
            config.prompt_optimizer.public_key = "pk-test".to_string();
            config.prompt_optimizer.secret_key = "sk-test".to_string();
            config.prompt_optimizer.capture_content = true;
        })
        .build_with_auto_env(&server)
        .await?;
    test.submit_turn_with_permission_profile(
        "修复 codex-rs/core/src/client.rs 的 error 日志问题，必须保持默认关闭，并通过 test 验收",
        PermissionProfile::Disabled,
    )
    .await?;

    let requests = wait_for_langfuse_requests(&server, /*expected*/ 2).await;
    let trace = requests
        .iter()
        .find(|(path, _)| path == "/api/public/otel/v1/traces")
        .expect("trace request should be reported")
        .1
        .clone();
    let score = requests
        .iter()
        .find(|(path, _)| path == "/api/public/scores")
        .expect("score request should be reported")
        .1
        .clone();

    let span = &trace["resourceSpans"][0]["scopeSpans"][0]["spans"][0];
    assert_eq!(span["name"], "codex-generation");
    assert_eq!(
        string_attribute(span, "langfuse.observation.input"),
        "修复 codex-rs/core/src/client.rs 的 error 日志问题，必须保持默认关闭，并通过 test 验收",
    );
    assert_eq!(
        string_attribute(span, "langfuse.observation.output"),
        "optimizer observed",
    );
    assert_eq!(string_attribute(span, "gen_ai.request.model"), "gpt-5");
    assert_eq!(score["traceId"], span["traceId"]);
    assert_eq!(score["observationId"], span["spanId"]);
    assert_eq!(score["name"], "prompt_quality");
    assert_eq!(score["dataType"], "NUMERIC");
    assert!(
        score["value"]
            .as_f64()
            .expect("score value should be numeric")
            > 0.0
    );

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn prompt_optimizer_report_failure_does_not_fail_turn() -> Result<()> {
    skip_if_no_network!(Ok(()));

    let server = start_mock_server().await;
    mount_prompt_optimizer_responses_turn(&server).await;
    let langfuse_host = server.uri();
    Mock::given(method("POST"))
        .and(path("/api/public/otel/v1/traces"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;

    let test = test_codex()
        .with_config(move |config| {
            config.prompt_optimizer.enabled = true;
            config.prompt_optimizer.langfuse_host = langfuse_host;
            config.prompt_optimizer.public_key = "pk-test".to_string();
            config.prompt_optimizer.secret_key = "sk-test".to_string();
            config.prompt_optimizer.timeout_ms = 500;
        })
        .build_with_auto_env(&server)
        .await?;

    test.submit_turn_with_permission_profile(
        "修复 file.rs error，并通过 test 验收，必须默认关闭",
        PermissionProfile::Disabled,
    )
    .await?;

    let requests = wait_for_langfuse_requests(&server, /*expected*/ 1).await;
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].0, "/api/public/otel/v1/traces");
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn prompt_optimizer_local_evaluator_reports_llm_score() -> Result<()> {
    skip_if_no_network!(Ok(()));

    let server = start_mock_server().await;
    mount_prompt_optimizer_responses_turn(&server).await;
    mount_langfuse_success(&server).await;
    mount_local_evaluator_success(&server).await;
    let server_uri = server.uri();

    let test = test_codex()
        .with_config(move |config| {
            config.prompt_optimizer.enabled = true;
            config.prompt_optimizer.langfuse_host = server_uri.clone();
            config.prompt_optimizer.public_key = "pk-test".to_string();
            config.prompt_optimizer.secret_key = "sk-test".to_string();
            config.prompt_optimizer.capture_content = true;
            config.prompt_optimizer.local_evaluator.enabled = true;
            config.prompt_optimizer.local_evaluator.base_url = server_uri;
            config.prompt_optimizer.local_evaluator.model = "local-evaluator".to_string();
        })
        .build_with_auto_env(&server)
        .await?;

    test.submit_turn_with_permission_profile(
        "修复 file.rs error，并通过 test 验收，必须默认关闭",
        PermissionProfile::Disabled,
    )
    .await?;

    let requests = wait_for_langfuse_requests(&server, /*expected*/ 3).await;
    let score_requests = requests
        .iter()
        .filter(|(path, _)| path == "/api/public/scores")
        .map(|(_, body)| body)
        .collect::<Vec<_>>();

    assert_eq!(score_requests.len(), 2);
    assert!(
        score_requests
            .iter()
            .any(|score| score["name"] == "prompt_quality")
    );
    let llm_score = score_requests
        .iter()
        .find(|score| score["name"] == "prompt_quality_llm")
        .expect("local evaluator score should be reported");
    assert_eq!(llm_score["value"], 0.82);
    assert!(
        llm_score["comment"]
            .as_str()
            .expect("comment should be a string")
            .contains("目标明确")
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn prompt_optimizer_local_evaluator_failure_does_not_fail_turn() -> Result<()> {
    skip_if_no_network!(Ok(()));

    let server = start_mock_server().await;
    mount_prompt_optimizer_responses_turn(&server).await;
    mount_langfuse_success(&server).await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let server_uri = server.uri();

    let test = test_codex()
        .with_config(move |config| {
            config.prompt_optimizer.enabled = true;
            config.prompt_optimizer.langfuse_host = server_uri.clone();
            config.prompt_optimizer.public_key = "pk-test".to_string();
            config.prompt_optimizer.secret_key = "sk-test".to_string();
            config.prompt_optimizer.local_evaluator.enabled = true;
            config.prompt_optimizer.local_evaluator.base_url = server_uri;
            config.prompt_optimizer.local_evaluator.model = "local-evaluator".to_string();
            config.prompt_optimizer.local_evaluator.timeout_ms = 500;
        })
        .build_with_auto_env(&server)
        .await?;

    test.submit_turn_with_permission_profile(
        "修复 file.rs error，并通过 test 验收，必须默认关闭",
        PermissionProfile::Disabled,
    )
    .await?;

    let requests = wait_for_langfuse_requests(&server, /*expected*/ 2).await;
    assert_eq!(
        requests
            .iter()
            .filter(|(path, _)| path == "/api/public/scores")
            .count(),
        1
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn prompt_optimizer_session_model_scores_when_evaluator_model_is_omitted() -> Result<()> {
    skip_if_no_network!(Ok(()));

    let server = start_mock_server().await;
    mount_prompt_optimizer_responses_turn(&server).await;
    mount_langfuse_success(&server).await;
    mount_session_evaluator_success(&server).await;
    let server_uri = server.uri();

    let test = test_codex()
        .with_config(move |config| {
            config.prompt_optimizer.enabled = true;
            config.prompt_optimizer.langfuse_host = server_uri;
            config.prompt_optimizer.public_key = "pk-test".to_string();
            config.prompt_optimizer.secret_key = "sk-test".to_string();
            config.prompt_optimizer.capture_content = true;
            config.prompt_optimizer.local_evaluator.enabled = true;
            config.prompt_optimizer.local_evaluator.model.clear();
            config.prompt_optimizer.local_evaluator.base_url.clear();
        })
        .build_with_auto_env(&server)
        .await?;

    test.submit_turn_with_permission_profile(
        "修复 file.rs error，并通过 test 验收，必须默认关闭",
        PermissionProfile::Disabled,
    )
    .await?;

    let requests = wait_for_langfuse_requests(&server, /*expected*/ 3).await;
    let llm_score = requests
        .iter()
        .filter(|(path, _)| path == "/api/public/scores")
        .map(|(_, body)| body)
        .find(|score| score["name"] == "prompt_quality_llm")
        .expect("session evaluator score should be reported");
    assert_eq!(llm_score["value"], 0.91);
    Ok(())
}

async fn mount_prompt_optimizer_responses_turn(server: &MockServer) {
    mount_sse_once(
        server,
        sse(vec![
            ev_response_created("resp-1"),
            ev_assistant_message("msg-1", "optimizer observed"),
            ev_completed("resp-1"),
        ]),
    )
    .await;
}

async fn mount_session_evaluator_success(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/v1/responses"))
        .and(body_string_contains("请评估下面这个用户 prompt"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "output_text": serde_json::json!({
                "score": 0.91,
                "reasons": ["目标明确"]
            }).to_string()
        })))
        .mount(server)
        .await;
}

async fn mount_langfuse_success(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/api/public/otel/v1/traces"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/public/scores"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .mount(server)
        .await;
}

async fn mount_local_evaluator_success(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "choices": [{
                "message": {
                    "content": serde_json::json!({
                        "score": 0.82,
                        "reasons": ["目标明确"],
                        "suggestions": ["补充回滚条件"],
                        "rewritten_prompt": "修复 file.rs error，并补充验收标准"
                    }).to_string()
                }
            }]
        })))
        .mount(server)
        .await;
}

async fn wait_for_langfuse_requests(server: &MockServer, expected: usize) -> Vec<(String, Value)> {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let requests = langfuse_requests(server).await;
            if requests.len() >= expected {
                return requests;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("timed out waiting for Langfuse requests")
}

async fn langfuse_requests(server: &MockServer) -> Vec<(String, Value)> {
    server
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|request| {
            let path = request.url.path().to_string();
            if !path.starts_with("/api/public/") {
                return None;
            }
            let body = serde_json::from_slice(&request.body).expect("Langfuse body should be JSON");
            Some((path, body))
        })
        .collect()
}

fn string_attribute(span: &Value, key: &str) -> String {
    span["attributes"]
        .as_array()
        .expect("span attributes should be an array")
        .iter()
        .find(|attribute| attribute["key"] == key)
        .and_then(|attribute| attribute["value"]["stringValue"].as_str())
        .expect("attribute should exist")
        .to_string()
}
