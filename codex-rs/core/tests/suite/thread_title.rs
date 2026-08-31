use anyhow::Result;
use codex_core::TurnInputRequest;
use codex_protocol::protocol::EventMsg;
use codex_protocol::user_input::UserInput;
use core_test_support::responses::ev_assistant_message;
use core_test_support::responses::ev_completed;
use core_test_support::responses::ev_function_call_with_namespace;
use core_test_support::responses::ev_response_created;
use core_test_support::responses::mount_sse_sequence;
use core_test_support::responses::sse;
use core_test_support::responses::start_mock_server;
use core_test_support::skip_if_no_network;
use core_test_support::test_codex::test_codex;
use core_test_support::wait_for_event;
use pretty_assertions::assert_eq;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn thread_title_tool_emits_proposal_without_changing_final_answer() -> Result<()> {
    skip_if_no_network!(Ok(()));

    const CALL_ID: &str = "thread-title-call";
    const TITLE: &str = "任务耗时与自动改名";
    const FINAL_ANSWER: &str = "已完成修改，并通过相关测试。";

    let server = start_mock_server().await;
    let responses = mount_sse_sequence(
        &server,
        vec![
            sse(vec![
                ev_response_created("resp-1"),
                ev_function_call_with_namespace(
                    CALL_ID,
                    "functions",
                    "set_thread_title",
                    &json!({ "title": TITLE }).to_string(),
                ),
                ev_completed("resp-1"),
            ]),
            sse(vec![
                ev_response_created("resp-2"),
                ev_assistant_message("final-message", FINAL_ANSWER),
                ev_completed("resp-2"),
            ]),
        ],
    )
    .await;
    let test = test_codex().build_with_auto_env(&server).await?;

    test.codex
        .start_or_steer_turn(TurnInputRequest::user_input(vec![UserInput::Text {
            text: "完成任务并生成标题".to_string(),
            text_elements: Vec::new(),
        }]))
        .await?;

    let proposal = wait_for_event(test.codex.as_ref(), |event| {
        matches!(event, EventMsg::ThreadTitleProposed(_))
    })
    .await;
    let EventMsg::ThreadTitleProposed(proposal) = proposal else {
        unreachable!("event predicate guarantees title proposal");
    };
    assert_eq!(proposal.title, TITLE);

    let final_message = wait_for_event(
        test.codex.as_ref(),
        |event| matches!(event, EventMsg::AgentMessage(message) if message.message == FINAL_ANSWER),
    )
    .await;
    let EventMsg::AgentMessage(final_message) = final_message else {
        unreachable!("event predicate guarantees final answer");
    };
    assert_eq!(final_message.message, FINAL_ANSWER);

    wait_for_event(test.codex.as_ref(), |event| {
        matches!(event, EventMsg::TurnComplete(_))
    })
    .await;

    let requests = responses.requests();
    assert_eq!(requests.len(), 2);
    assert!(
        requests[0].body_json()["tools"]
            .as_array()
            .is_some_and(|tools| tools
                .iter()
                .any(|tool| { tool["type"] == "function" && tool["name"] == "set_thread_title" }))
    );
    assert_eq!(
        requests[1].function_call_output_text(CALL_ID),
        Some(r#"{"accepted":true}"#.to_string())
    );

    Ok(())
}
