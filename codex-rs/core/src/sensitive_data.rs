use codex_protocol::models::AgentMessageInputContent;
use codex_protocol::models::ContentItem;
use codex_protocol::models::FunctionCallOutputBody;
use codex_protocol::models::FunctionCallOutputContentItem;
use codex_protocol::models::ResponseItem;
use regex_lite::Regex;
use std::sync::LazyLock;

const REDACTED: &str = "[REDACTED]";

// These expressions are fixed source literals. A compile failure is a developer error that must
// fail immediately rather than silently disabling this security boundary.
#[allow(clippy::expect_used)]
static KEY_VALUE_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)(api[_-]?key|access[_-]?key|access[_-]?secret|client[_-]?secret|secret|password|passwd|token|authorization|cookie)(\s*[=:]\s*)(bearer\s+[A-Za-z0-9._~+/-]+=*|'[^']*'|\"[^\"]*\"|[^\s,;}]*)"#,
    )
    .expect("sensitive key/value regex must compile")
});
#[allow(clippy::expect_used)]
static BEARER_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bbearer\s+[A-Za-z0-9._~+/-]+=*").expect("bearer token regex must compile")
});
#[allow(clippy::expect_used)]
static OPENAI_STYLE_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bsk-[A-Za-z0-9_-]{12,}\b").expect("API key regex must compile"));
#[allow(clippy::expect_used)]
static AWS_ACCESS_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b").expect("AWS access key regex must compile")
});
#[allow(clippy::expect_used)]
static URL_CREDENTIALS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(https?://[^:/\s]+:)[^@/\s]+@").expect("URL credentials regex must compile")
});
#[allow(clippy::expect_used)]
static PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----")
        .expect("private key regex must compile")
});

/// Replaces common credential forms while preserving surrounding diagnostic context.
///
/// Detection is deliberately deterministic and local. Unknown text is returned unchanged;
/// malformed or partial credential assignments have their value replaced when a recognized
/// sensitive key is present.
pub(crate) fn redact_sensitive_text(text: &str) -> String {
    let text = PRIVATE_KEY.replace_all(text, REDACTED);
    let text = KEY_VALUE_SECRET.replace_all(&text, |caps: &regex_lite::Captures<'_>| {
        format!("{}{}{}", &caps[1], &caps[2], REDACTED)
    });
    let text = BEARER_TOKEN.replace_all(&text, format!("Bearer {REDACTED}"));
    let text = OPENAI_STYLE_KEY.replace_all(&text, REDACTED);
    let text = AWS_ACCESS_KEY.replace_all(&text, REDACTED);
    URL_CREDENTIALS
        .replace_all(&text, |caps: &regex_lite::Captures<'_>| {
            format!("{}{REDACTED}@", &caps[1])
        })
        .into_owned()
}

/// Redacts only model-visible textual payloads and intentionally preserves protocol identifiers,
/// encrypted fields, binary/image URLs, and tool-call arguments needed for execution.
pub(crate) fn redact_response_items(items: &mut [ResponseItem]) {
    for item in items {
        match item {
            ResponseItem::Message { content, .. } => redact_content_items(content),
            ResponseItem::AgentMessage { content, .. } => {
                for part in content {
                    if let AgentMessageInputContent::InputText { text } = part {
                        *text = redact_sensitive_text(text);
                    }
                }
            }
            ResponseItem::FunctionCallOutput { output, .. }
            | ResponseItem::CustomToolCallOutput { output, .. } => redact_tool_output(output),
            _ => {}
        }
    }
}

fn redact_content_items(items: &mut [ContentItem]) {
    for item in items {
        match item {
            ContentItem::InputText { text } | ContentItem::OutputText { text } => {
                *text = redact_sensitive_text(text);
            }
            ContentItem::InputImage { .. } | ContentItem::InputAudio { .. } => {}
        }
    }
}

fn redact_tool_output(output: &mut codex_protocol::models::FunctionCallOutputPayload) {
    match &mut output.body {
        FunctionCallOutputBody::Text(text) => *text = redact_sensitive_text(text),
        FunctionCallOutputBody::ContentItems(items) => {
            for item in items {
                if let FunctionCallOutputContentItem::InputText { text } = item {
                    *text = redact_sensitive_text(text);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "sensitive_data_tests.rs"]
mod tests;
