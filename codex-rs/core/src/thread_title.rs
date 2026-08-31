//! Validation and plain-text normalization for model-proposed thread titles.

const MAX_THREAD_TITLE_CHARS: usize = 48;

/// Converts a model-proposed title to bounded plain text.
///
/// Markdown links keep their visible label, while images, URL destinations, bare URLs, HTML tags,
/// and Markdown formatting markers are removed. Returning `None` means no usable text remains.
pub fn sanitize_thread_title(input: &str) -> Option<String> {
    let without_markup = strip_markup_and_urls(input);
    let normalized = without_markup
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if normalized.is_empty() {
        return None;
    }

    let mut title = normalized
        .chars()
        .take(MAX_THREAD_TITLE_CHARS + 1)
        .collect::<String>();
    if title.chars().count() > MAX_THREAD_TITLE_CHARS {
        title = title.chars().take(MAX_THREAD_TITLE_CHARS).collect();
        title.push('…');
    }
    Some(title)
}

fn strip_markup_and_urls(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;
    while index < input.len() {
        let remaining = &input[index..];
        if let Some(consumed) = markdown_image_len(remaining) {
            index += consumed;
            continue;
        }
        if let Some((label, consumed)) = markdown_link(remaining) {
            output.push_str(label);
            index += consumed;
            continue;
        }
        if let Some(consumed) = angle_tag_or_url_len(remaining) {
            index += consumed;
            continue;
        }
        if remaining.starts_with("https://") || remaining.starts_with("http://") {
            index += remaining
                .find(char::is_whitespace)
                .unwrap_or(remaining.len());
            continue;
        }

        let Some(character) = remaining.chars().next() else {
            break;
        };
        if !matches!(character, '#' | '*' | '_' | '~' | '`' | '>' | '|') {
            output.push(character);
        }
        index += character.len_utf8();
    }
    output
}

fn markdown_image_len(input: &str) -> Option<usize> {
    let label_end = input.strip_prefix("![")?.find("](")? + 2;
    let destination_end = input[label_end + 1..].find(')')?;
    Some(label_end + 1 + destination_end + 1)
}

fn markdown_link(input: &str) -> Option<(&str, usize)> {
    let label_end = input.strip_prefix('[')?.find("](")? + 1;
    let destination_end = input[label_end + 1..].find(')')?;
    let label = &input[1..label_end];
    Some((label, label_end + 1 + destination_end + 1))
}

fn angle_tag_or_url_len(input: &str) -> Option<usize> {
    let remaining = input.strip_prefix('<')?;
    let end = remaining.find('>')?;
    Some(end + 2)
}

#[cfg(test)]
#[path = "thread_title_tests.rs"]
mod tests;
