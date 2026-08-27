#![allow(clippy::unwrap_used)]

use anyhow::Result;
use codex_features::Feature;
use core_test_support::responses;
use core_test_support::responses::ev_assistant_message;
use core_test_support::responses::ev_completed;
use core_test_support::responses::ev_custom_tool_call;
use core_test_support::responses::ev_reasoning_item;
use core_test_support::responses::ev_response_created;
use core_test_support::responses::sse;
use core_test_support::skip_if_no_network;
use core_test_support::test_codex::test_codex;
use pretty_assertions::assert_eq;
use serde_json::Value;

fn function_call_outputs(req: &responses::ResponsesRequest) -> Vec<Value> {
    req.input()
        .iter()
        .filter(|item| item.get("type").and_then(Value::as_str) == Some("function_call_output"))
        .cloned()
        .collect()
}

fn output_text(item: &Value) -> String {
    match item.get("output") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// If exec yields and the model stops without calling wait, the turn must keep
/// going until the live cell finishes and the result is given back to the model.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn code_mode_auto_waits_when_model_stops_after_yield() -> Result<()> {
    skip_if_no_network!(Ok(()));

    let server = responses::start_mock_server().await;
    let mut builder = test_codex()
        .with_model("test-gpt-5.1-codex")
        .with_config(|config| {
            config
                .features
                .enable(Feature::CodeMode)
                .expect("code mode should be enabled");
        });
    let test = builder.build_with_auto_env(&server).await?;

    let mock = responses::mount_sse_sequence(
        &server,
        vec![
            sse(vec![
                ev_response_created("resp-1"),
                ev_custom_tool_call(
                    "call-1",
                    "exec",
                    concat!(
                        "yield_control();\n",
                        "await new Promise((resolve) => setTimeout(resolve, 400));\n",
                        "text(\"AUTO_WAIT_DONE\");\n",
                    ),
                ),
                ev_completed("resp-1"),
            ]),
            sse(vec![
                ev_response_created("resp-2"),
                ev_reasoning_item("rs-1", &["I should wait"], &["Let me use the wait tool."]),
                ev_completed("resp-2"),
            ]),
            sse(vec![
                ev_response_created("resp-3"),
                ev_assistant_message("msg-1", "continued after auto-wait"),
                ev_completed("resp-3"),
            ]),
        ],
    )
    .await;

    test.submit_turn("run a background cell").await?;

    let requests = mock.requests();
    assert_eq!(
        requests.len(),
        3,
        "auto-wait should sample again after the model stops without wait"
    );

    let wait_outputs = function_call_outputs(&requests[2]);
    assert!(
        wait_outputs.iter().any(|item| {
            let text = output_text(item);
            text.contains("AUTO_WAIT_DONE") || text.contains("Script completed")
        }),
        "third model request should include the auto-wait cell result, got {wait_outputs:?}"
    );

    Ok(())
}
