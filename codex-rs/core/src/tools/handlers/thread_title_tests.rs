use super::*;

#[test]
fn parses_and_trims_plain_title() {
    assert_eq!(
        parse_title_arguments(r#"{"title":"  修复任务耗时展示  "}"#).expect("valid title"),
        "修复任务耗时展示"
    );
}

#[test]
fn rejects_empty_title() {
    let error = parse_title_arguments(r#"{"title":"   "}"#).expect_err("empty title");
    assert!(error.to_string().contains("must contain plain text"));
}

#[test]
fn rejects_unknown_arguments() {
    let error = parse_title_arguments(r#"{"title":"有效标题","model":"fixed"}"#)
        .expect_err("unknown model argument");
    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn tool_prompt_requires_whole_conversation_and_preserves_failure_semantics() {
    let ToolSpec::Function(spec) = ThreadTitleHandler.spec() else {
        panic!("thread title tool must be a function");
    };
    assert!(spec.description.contains("whole relevant conversation"));
    assert!(spec.description.contains("exactly once"));
    assert!(spec.description.contains("failed, interrupted, or blocked"));
    assert!(!spec.description.contains("fixed model"));
}
