use codex_app_server_protocol::UserInput;

const AUTO_THREAD_TITLE_MAX_CHARS: usize = 48;

pub(super) fn auto_thread_title_from_user_input(items: &[UserInput]) -> Option<String> {
    items.iter().find_map(|item| match item {
        UserInput::Text { text, .. } => title_from_text(text),
        UserInput::Image { .. }
        | UserInput::LocalImage { .. }
        | UserInput::Audio { .. }
        | UserInput::LocalAudio { .. }
        | UserInput::Skill { .. }
        | UserInput::Mention { .. } => None,
    })
}

fn title_from_text(text: &str) -> Option<String> {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return None;
    }

    let mut title = normalized
        .chars()
        .take(AUTO_THREAD_TITLE_MAX_CHARS + 1)
        .collect::<String>();
    if title.chars().count() > AUTO_THREAD_TITLE_MAX_CHARS {
        title.truncate(
            title
                .char_indices()
                .nth(AUTO_THREAD_TITLE_MAX_CHARS)
                .map(|(idx, _)| idx)
                .unwrap_or(title.len()),
        );
        title.push('…');
    }

    Some(title)
}

#[cfg(test)]
#[path = "thread_title_tests.rs"]
mod tests;
