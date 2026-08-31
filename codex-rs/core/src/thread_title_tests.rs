use super::*;
use pretty_assertions::assert_eq;

#[test]
fn keeps_plain_text_and_markdown_link_label() {
    assert_eq!(
        sanitize_thread_title("## 修复 [Codex 状态栏](https://example.com/docs) **耗时**"),
        Some("修复 Codex 状态栏 耗时".to_string())
    );
}

#[test]
fn removes_images_bare_urls_and_html() {
    assert_eq!(
        sanitize_thread_title(
            "排查 ![截图](https://example.com/a.png) https://example.com/log <b>失败</b>"
        ),
        Some("排查 失败".to_string())
    );
}

#[test]
fn rejects_title_with_no_plain_text() {
    assert_eq!(
        sanitize_thread_title("![截图](image.png) https://example.com"),
        None
    );
}

#[test]
fn truncates_unicode_title_at_character_boundary() {
    let input = "任务".repeat(25);
    let title = sanitize_thread_title(&input).expect("non-empty title");
    assert_eq!(title.chars().count(), MAX_THREAD_TITLE_CHARS + 1);
    assert!(title.ends_with('…'));
}
