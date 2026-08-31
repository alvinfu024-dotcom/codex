use crate::function_tool::FunctionCallError;
use crate::tools::context::FunctionToolOutput;
use crate::tools::context::ToolInvocation;
use crate::tools::context::ToolPayload;
use crate::tools::context::boxed_tool_output;
use crate::tools::handlers::parse_arguments;
use crate::tools::registry::CoreToolRuntime;
use crate::tools::registry::ToolExecutor;
use codex_protocol::protocol::EventMsg;
use codex_protocol::protocol::ThreadTitleProposedEvent;
use codex_tools::JsonSchema;
use codex_tools::ResponsesApiTool;
use codex_tools::ToolName;
use codex_tools::ToolSpec;
use serde::Deserialize;
use std::collections::BTreeMap;

const TOOL_NAME: &str = "set_thread_title";
const TOOL_DESCRIPTION: &str = "After successfully completing each user task, call this exactly once immediately before the final answer. Summarize the completed task's main topic using the whole relevant conversation, not merely the latest message. Provide a concise plain-text title; omit URLs, image references, Markdown, status text, and model names. Do not call this for failed, interrupted, or blocked tasks.";

pub struct ThreadTitleHandler;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThreadTitleArgs {
    title: String,
}

impl ToolExecutor<ToolInvocation> for ThreadTitleHandler {
    fn tool_name(&self) -> ToolName {
        ToolName::plain(TOOL_NAME)
    }

    fn spec(&self) -> ToolSpec {
        let properties = BTreeMap::from([(
            "title".to_string(),
            JsonSchema::string(Some(
                "A short plain-text title summarizing the successfully completed task.".to_string(),
            )),
        )]);
        ToolSpec::Function(ResponsesApiTool {
            name: TOOL_NAME.to_string(),
            description: TOOL_DESCRIPTION.to_string(),
            strict: false,
            defer_loading: None,
            parameters: JsonSchema::object(
                properties,
                Some(vec!["title".to_string()]),
                /*additional_properties*/ Some(false.into()),
            ),
            output_schema: None,
        })
    }

    fn handle(&self, invocation: ToolInvocation) -> codex_tools::ToolExecutorFuture<'_> {
        Box::pin(async move {
            let ToolInvocation {
                session,
                turn,
                payload,
                ..
            } = invocation;
            let ToolPayload::Function { arguments } = payload else {
                return Err(FunctionCallError::RespondToModel(format!(
                    "{TOOL_NAME} handler received unsupported payload"
                )));
            };
            let title = parse_title_arguments(&arguments)?;
            session
                .send_event(
                    turn.as_ref(),
                    EventMsg::ThreadTitleProposed(ThreadTitleProposedEvent { title }),
                )
                .await;
            Ok(boxed_tool_output(FunctionToolOutput::from_text(
                r#"{"accepted":true}"#.to_string(),
                /*success*/ Some(true),
            )))
        })
    }
}

impl CoreToolRuntime for ThreadTitleHandler {
    fn is_builtin_control_tool(&self) -> bool {
        true
    }
}

fn parse_title_arguments(arguments: &str) -> Result<String, FunctionCallError> {
    let args: ThreadTitleArgs = parse_arguments(arguments)?;
    let Some(title) = crate::thread_title::sanitize_thread_title(&args.title) else {
        return Err(FunctionCallError::RespondToModel(
            "title must contain plain text after removing links and images".to_string(),
        ));
    };
    Ok(title)
}

#[cfg(test)]
#[path = "thread_title_tests.rs"]
mod tests;
