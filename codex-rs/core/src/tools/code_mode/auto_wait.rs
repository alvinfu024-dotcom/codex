//! Resume yielded code-mode cells when the model stops without calling `wait`.
//!
//! A yielded `exec` cell stays live until someone waits on it. If the model
//! produces no follow-up tool call, the turn loop would otherwise complete and
//! abandon that work. This module waits those cells to a terminal result and
//! records the output so sampling can continue.

use std::sync::Arc;
use std::time::Instant;

use codex_code_mode::CellId;
use codex_code_mode::RuntimeResponse;
use codex_code_mode::WaitOutcome;
use codex_code_mode::WaitRequest;
use codex_protocol::models::FunctionCallOutputBody;
use codex_protocol::models::FunctionCallOutputContentItem;
use codex_protocol::models::FunctionCallOutputPayload;
use codex_protocol::models::ResponseItem;
use tokio_util::sync::CancellationToken;

use super::DEFAULT_WAIT_YIELD_TIME_MS;
use super::ExecContext;
use super::WAIT_TOOL_NAME;
use super::handle_runtime_response;
use crate::session::session::Session;
use crate::session::turn_context::TurnContext;

/// Result of attempting to drain live code-mode cells after the model stops.
pub(crate) enum AutoWaitOutcome {
    /// At least one live cell was waited on and recorded into history.
    Waited,
    /// There were no live cells to wait on.
    NoLiveCells,
    /// The turn was cancelled while waiting.
    Cancelled,
}

/// Waits for every live code-mode cell to finish, then records `wait` outputs.
pub(crate) async fn maybe_auto_wait_live_cells(
    session: &Arc<Session>,
    turn: &Arc<TurnContext>,
    cancellation_token: &CancellationToken,
) -> AutoWaitOutcome {
    let cell_ids = session.services.code_mode_service.live_cell_ids();
    if cell_ids.is_empty() {
        return AutoWaitOutcome::NoLiveCells;
    }

    let exec = ExecContext {
        session: Arc::clone(session),
        turn: Arc::clone(turn),
    };
    let mut waited = false;
    for cell_id in cell_ids {
        if cancellation_token.is_cancelled() {
            return AutoWaitOutcome::Cancelled;
        }
        match wait_cell_until_terminal(&exec, cell_id, cancellation_token).await {
            Some(items) => {
                for item in items {
                    session
                        .record_response_item_and_emit_turn_item(turn.as_ref(), item)
                        .await;
                }
                waited = true;
            }
            None => return AutoWaitOutcome::Cancelled,
        }
    }

    if waited {
        AutoWaitOutcome::Waited
    } else {
        AutoWaitOutcome::NoLiveCells
    }
}

async fn wait_cell_until_terminal(
    exec: &ExecContext,
    cell_id: CellId,
    cancellation_token: &CancellationToken,
) -> Option<Vec<ResponseItem>> {
    let wait_id = uuid::Uuid::new_v4();
    let call_id = format!("auto-wait-{wait_id}");
    let arguments = serde_json::json!({ "cell_id": cell_id.as_str() }).to_string();
    let started_at = Instant::now();

    loop {
        if cancellation_token.is_cancelled() {
            return None;
        }
        let wait_result = tokio::select! {
            biased;
            _ = cancellation_token.cancelled() => return None,
            wait_result = exec.session.services.code_mode_service.wait(WaitRequest {
                cell_id: cell_id.clone(),
                yield_time_ms: DEFAULT_WAIT_YIELD_TIME_MS,
            }) => wait_result,
        };

        let wait_response = match wait_result {
            Ok(wait_response) => wait_response,
            Err(error) => {
                exec.session
                    .services
                    .code_mode_service
                    .finish_cell_dispatch(&cell_id);
                return Some(vec![
                    wait_function_call(call_id.clone(), arguments),
                    wait_function_call_output(
                        call_id,
                        vec![FunctionCallOutputContentItem::InputText {
                            text: format!("Script error:\n{error}"),
                        }],
                        Some(false),
                    ),
                ]);
            }
        };

        if let WaitOutcome::LiveCell(response) = &wait_response {
            if !matches!(response, RuntimeResponse::Yielded { .. }) {
                close_terminal_cell(exec, response);
            }
        } else {
            exec.session
                .services
                .code_mode_service
                .finish_cell_dispatch(&cell_id);
        }

        exec.session.services.elicitations.wait_until_clear().await;
        let runtime_response = RuntimeResponse::from(wait_response);
        if matches!(runtime_response, RuntimeResponse::Yielded { .. }) {
            continue;
        }
        let output = handle_runtime_response(
            exec,
            runtime_response,
            /*max_output_tokens*/ None,
            started_at.elapsed(),
        )
        .await
        .unwrap_or_else(|error| {
            crate::tools::context::FunctionToolOutput::from_text(
                format!("Script error:\n{error}"),
                Some(false),
            )
        });

        return Some(vec![
            wait_function_call(call_id.clone(), arguments),
            wait_function_call_output(call_id, output.body, output.success),
        ]);
    }
}

fn close_terminal_cell(exec: &ExecContext, response: &RuntimeResponse) {
    let cell_id = match response {
        RuntimeResponse::Yielded { cell_id, .. }
        | RuntimeResponse::Terminated { cell_id, .. }
        | RuntimeResponse::Result { cell_id, .. } => cell_id,
    };
    exec.session
        .services
        .rollout_thread_trace
        .code_cell_trace_context(exec.turn.sub_id.as_str(), cell_id.as_str())
        .record_ended(response);
    exec.session
        .services
        .code_mode_service
        .finish_cell_dispatch(cell_id);
    exec.session
        .services
        .analytics_events_client
        .track_code_mode_tool_call(codex_analytics::CodeModeToolCallFact::CellClosed {
            thread_id: exec.session.thread_id.to_string(),
            turn_id: exec.turn.sub_id.clone(),
            cell_id: cell_id.to_string(),
        });
}

fn wait_function_call(call_id: String, arguments: String) -> ResponseItem {
    ResponseItem::FunctionCall {
        id: None,
        name: WAIT_TOOL_NAME.to_string(),
        namespace: None,
        arguments,
        encrypted_function_args: None,
        call_id,
        internal_chat_message_metadata_passthrough: None,
    }
}

fn wait_function_call_output(
    call_id: String,
    body: Vec<FunctionCallOutputContentItem>,
    success: Option<bool>,
) -> ResponseItem {
    let body = match body.as_slice() {
        [FunctionCallOutputContentItem::InputText { text }] => {
            FunctionCallOutputBody::Text(text.clone())
        }
        _ => FunctionCallOutputBody::ContentItems(body),
    };
    ResponseItem::FunctionCallOutput {
        id: None,
        call_id: Some(call_id),
        name: Some(WAIT_TOOL_NAME.to_string()),
        namespace: None,
        output: FunctionCallOutputPayload { body, success },
        internal_chat_message_metadata_passthrough: None,
    }
}
