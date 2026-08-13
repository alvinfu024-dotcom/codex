use super::*;
use pretty_assertions::assert_eq;

fn text_input(text: &str) -> UserInput {
    UserInput::Text {
        text: text.to_string(),
        text_elements: Vec::new(),
    }
}

#[test]
fn auto_thread_title_collapses_whitespace() {
    assert_eq!(
        auto_thread_title_from_user_input(&[text_input("  fix   tab\n title\tmvp  ")]),
        Some("fix tab title mvp".to_string()),
    );
}

#[test]
fn auto_thread_title_truncates_long_text() {
    assert_eq!(
        auto_thread_title_from_user_input(&[text_input(
            "Implement a small MVP that updates the navigation tab title from the current task",
        )]),
        Some("Implement a small MVP that updates the navigatio…".to_string()),
    );
}

#[test]
fn auto_thread_title_uses_first_non_empty_text() {
    assert_eq!(
        auto_thread_title_from_user_input(&[
            UserInput::LocalImage {
                detail: None,
                path: "screenshot.png".into(),
            },
            text_input("   "),
            text_input("Name this tab"),
        ]),
        Some("Name this tab".to_string()),
    );
}
