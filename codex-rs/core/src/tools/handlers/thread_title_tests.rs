use super::*;

#[test]
fn parses_and_trims_plain_title() {
    assert_eq!(
        parse_title_arguments(r#"{"title":"  修复任务耗时展示  "}"#).expect("valid title"),
        "修复任务耗时展示"
    );
}

#[test]
fn preserves_rolling_and_current_summary_format() {
    assert_eq!(
        parse_title_arguments(r#"{"title":"标题机制调整：修复任务耗时展示"}"#)
            .expect("valid title"),
        "标题机制调整：修复任务耗时展示"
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
fn tool_prompt_updates_each_task_and_refreshes_summary_every_five_tasks() {
    let ToolSpec::Function(spec) = ThreadTitleHandler.spec() else {
        panic!("thread title tool must be a function");
    };
    assert!(
        spec.description
            .contains("each successfully completed user task")
    );
    assert!(
        spec.description
            .contains("exactly once immediately before the final answer")
    );
    assert!(
        spec.description
            .contains("Every five successfully completed user tasks")
    );
    assert!(
        spec.description
            .contains("Initialize a rolling summary of the relevant conversation on the first")
    );
    assert!(spec.description.contains("Always use"));
    assert!(
        spec.description
            .contains("<rolling summary>：<current task summary>")
    );
    assert!(spec.description.contains("Do not add a fixed prefix"));
    assert!(spec.description.contains("failed, interrupted, or blocked"));
    assert!(!spec.description.contains("fixed model"));
}
