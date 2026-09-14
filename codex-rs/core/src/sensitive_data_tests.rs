use super::*;
use pretty_assertions::assert_eq;

#[test]
fn redacts_common_credentials_and_preserves_context() {
    let input = "password=hunter2 Authorization: Bearer abc.def-123 api_key='value'";

    assert_eq!(
        redact_sensitive_text(input),
        "password=[REDACTED] Authorization: [REDACTED] api_key=[REDACTED]"
    );
}

#[test]
fn redacts_credentials_at_boundaries_without_changing_safe_text() {
    assert_eq!(redact_sensitive_text("token="), "token=[REDACTED]");
    assert_eq!(
        redact_sensitive_text("run test and keep tokenization unchanged"),
        "run test and keep tokenization unchanged"
    );
}

#[test]
fn redacts_model_visible_fields_but_preserves_call_ids_and_encrypted_content() {
    let mut items = vec![ResponseItem::FunctionCallOutput {
        id: None,
        call_id: Some("sk-call-id-must-stay".to_string()),
        name: None,
        namespace: None,
        output: codex_protocol::models::FunctionCallOutputPayload::from_content_items(vec![
            FunctionCallOutputContentItem::InputText {
                text: "password=visible".to_string(),
            },
            FunctionCallOutputContentItem::EncryptedContent {
                encrypted_content: "sk-encrypted-must-stay".to_string(),
            },
        ]),
        internal_chat_message_metadata_passthrough: None,
    }];

    redact_response_items(&mut items);

    let ResponseItem::FunctionCallOutput {
        call_id, output, ..
    } = &items[0]
    else {
        panic!("expected function call output");
    };
    assert_eq!(call_id.as_deref(), Some("sk-call-id-must-stay"));
    assert_eq!(
        output.content_items(),
        Some(
            [
                FunctionCallOutputContentItem::InputText {
                    text: "password=[REDACTED]".to_string(),
                },
                FunctionCallOutputContentItem::EncryptedContent {
                    encrypted_content: "sk-encrypted-must-stay".to_string(),
                },
            ]
            .as_slice()
        )
    );
}

#[test]
fn redacts_complete_message_after_secret_is_split_across_stream_chunks() {
    let streamed_chunks = ["Authorization: Bea", "rer split.secret.value"];
    let mut items = vec![ResponseItem::Message {
        id: None,
        role: "assistant".to_string(),
        content: vec![ContentItem::OutputText {
            text: streamed_chunks.concat(),
        }],
        phase: None,
        internal_chat_message_metadata_passthrough: None,
    }];

    redact_response_items(&mut items);

    let ResponseItem::Message { content, .. } = &items[0] else {
        panic!("expected message");
    };
    assert_eq!(
        content,
        &[ContentItem::OutputText {
            text: "Authorization: [REDACTED]".to_string(),
        }]
    );
}
