//! Theme-derived styling for the configurable footer statusline.

use ratatui::prelude::Stylize;
use ratatui::style::Color;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::text::Span;

use super::status_line_setup::StatusLineItem;
use crate::render::highlight::foreground_style_for_scopes;

const STATUS_LINE_SEPARATOR: &str = " · ";
const STATUS_LINE_COLOR_SATURATION_PERCENT: u16 = 85;
const STATUS_LINE_COLOR_BRIGHTNESS_PERCENT: u16 = 100;
const STATUS_DASHBOARD_BAR_WIDTH: usize = 10;
/// Context usage above this percentage is rendered with a warning accent.
const CONTEXT_USAGE_WARNING_THRESHOLD_PERCENT: i64 = 60;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StatusLineAccent {
    Model,
    Path,
    Branch,
    State,
    Usage,
    Limit,
    Metadata,
    Mode,
    Thread,
    Progress,
    Warning,
}

impl StatusLineAccent {
    fn for_item(item: StatusLineItem) -> Self {
        match item {
            StatusLineItem::ModelName
            | StatusLineItem::ModelWithReasoning
            | StatusLineItem::Reasoning => Self::Model,
            StatusLineItem::CurrentDir | StatusLineItem::ProjectRoot => Self::Path,
            StatusLineItem::GitBranch
            | StatusLineItem::McpServers
            | StatusLineItem::PullRequestNumber
            | StatusLineItem::BranchChanges => Self::Branch,
            StatusLineItem::Status => Self::State,
            StatusLineItem::ContextRemaining
            | StatusLineItem::ContextUsed
            | StatusLineItem::ContextWindowSize
            | StatusLineItem::UsedTokens
            | StatusLineItem::TotalInputTokens
            | StatusLineItem::TotalOutputTokens
            | StatusLineItem::ThreadCredits
            | StatusLineItem::EstimatedThreadCost => Self::Usage,
            StatusLineItem::FiveHourLimit | StatusLineItem::WeeklyLimit => Self::Limit,
            StatusLineItem::CodexVersion | StatusLineItem::Hostname | StatusLineItem::SessionId => {
                Self::Metadata
            }
            StatusLineItem::FastMode | StatusLineItem::RawOutput => Self::Mode,
            StatusLineItem::Permissions => Self::Mode,
            StatusLineItem::ApprovalMode => Self::Mode,
            StatusLineItem::ThreadName
            | StatusLineItem::ThreadTitle
            | StatusLineItem::WorkspaceHeadline => Self::Thread,
            StatusLineItem::TaskProgress => Self::Progress,
        }
    }

    fn scopes(self) -> &'static [&'static str] {
        match self {
            Self::Model => &["entity.name.type", "support.type", "variable"],
            Self::Path => &["string", "markup.underline.link"],
            Self::Branch => &["entity.name.function", "entity.name.tag"],
            Self::State => &["keyword.control", "keyword"],
            Self::Usage => &["constant.numeric", "constant"],
            Self::Limit => &["constant.language", "storage.type"],
            Self::Metadata => &["comment", "constant.other"],
            Self::Mode => &["storage.modifier", "keyword.operator"],
            Self::Thread => &["markup.heading", "entity.name.section"],
            Self::Progress => &["markup.inserted", "constant.numeric"],
            Self::Warning => &["diagnostic.error", "markup.deleted", "invalid"],
        }
    }

    fn fallback_style(self) -> Style {
        match self {
            Self::Model | Self::State | Self::Metadata | Self::Mode => Style::default().cyan(),
            Self::Path | Self::Usage | Self::Progress => Style::default().green(),
            Self::Branch | Self::Limit | Self::Thread => Style::default().magenta(),
            Self::Warning => Style::default().red(),
        }
    }
}

pub(crate) fn status_line_from_segments<I>(
    segments: I,
    use_theme_colors: bool,
) -> Option<Line<'static>>
where
    I: IntoIterator<Item = (StatusLineItem, String)>,
{
    status_line_from_segments_with_resolver(segments, use_theme_colors, |accent| {
        foreground_style_for_scopes(accent.scopes())
    })
}

/// Builds the native multi-row status dashboard used by the custom TUI.
///
/// Rows are grouped by purpose so identity, live limits, and cumulative token
/// totals remain scannable without relying on an external terminal wrapper.
pub(crate) fn status_dashboard_from_segments<I>(
    segments: I,
    use_theme_colors: bool,
) -> Vec<Line<'static>>
where
    I: IntoIterator<Item = (StatusLineItem, String)>,
{
    let mut identity = Vec::new();
    let mut live_usage = Vec::new();
    let mut tokens = Vec::new();
    let mut mcp = Vec::new();

    for segment @ (item, _) in segments {
        match item {
            StatusLineItem::McpServers => mcp.push(segment),
            StatusLineItem::ContextRemaining
            | StatusLineItem::ContextUsed
            | StatusLineItem::FiveHourLimit
            | StatusLineItem::WeeklyLimit => live_usage.push(segment),
            StatusLineItem::UsedTokens
            | StatusLineItem::TotalInputTokens
            | StatusLineItem::TotalOutputTokens
            | StatusLineItem::ThreadCredits
            | StatusLineItem::EstimatedThreadCost => tokens.push(segment),
            StatusLineItem::ModelName
            | StatusLineItem::ModelWithReasoning
            | StatusLineItem::Reasoning
            | StatusLineItem::CurrentDir
            | StatusLineItem::ProjectRoot
            | StatusLineItem::Hostname
            | StatusLineItem::GitBranch
            | StatusLineItem::PullRequestNumber
            | StatusLineItem::BranchChanges
            | StatusLineItem::Status
            | StatusLineItem::Permissions
            | StatusLineItem::ApprovalMode
            | StatusLineItem::CodexVersion
            | StatusLineItem::ContextWindowSize
            | StatusLineItem::SessionId
            | StatusLineItem::FastMode
            | StatusLineItem::RawOutput
            | StatusLineItem::ThreadTitle
            | StatusLineItem::ThreadName
            | StatusLineItem::WorkspaceHeadline
            | StatusLineItem::TaskProgress => identity.push(segment),
        }
    }

    identity.sort_by_key(|(item, _)| match item {
        StatusLineItem::ModelName | StatusLineItem::ModelWithReasoning => 0,
        StatusLineItem::Reasoning => 1,
        StatusLineItem::ContextWindowSize => 2,
        StatusLineItem::CurrentDir | StatusLineItem::ProjectRoot | StatusLineItem::Hostname => 3,
        StatusLineItem::GitBranch
        | StatusLineItem::PullRequestNumber
        | StatusLineItem::BranchChanges => 4,
        StatusLineItem::Status
        | StatusLineItem::Permissions
        | StatusLineItem::ApprovalMode
        | StatusLineItem::CodexVersion
        | StatusLineItem::SessionId
        | StatusLineItem::FastMode
        | StatusLineItem::RawOutput
        | StatusLineItem::ThreadTitle
        | StatusLineItem::ThreadName
        | StatusLineItem::WorkspaceHeadline
        | StatusLineItem::TaskProgress => 5,
        StatusLineItem::ContextRemaining
        | StatusLineItem::ContextUsed
        | StatusLineItem::FiveHourLimit
        | StatusLineItem::WeeklyLimit
        | StatusLineItem::UsedTokens
        | StatusLineItem::TotalInputTokens
        | StatusLineItem::TotalOutputTokens
        | StatusLineItem::ThreadCredits
        | StatusLineItem::EstimatedThreadCost
        | StatusLineItem::McpServers => 6,
    });
    tokens.sort_by_key(|(item, _)| match item {
        StatusLineItem::UsedTokens => 0,
        StatusLineItem::TotalInputTokens => 1,
        StatusLineItem::TotalOutputTokens => 2,
        StatusLineItem::ThreadCredits => 3,
        StatusLineItem::EstimatedThreadCost => 4,
        StatusLineItem::ModelName
        | StatusLineItem::ModelWithReasoning
        | StatusLineItem::Reasoning
        | StatusLineItem::CurrentDir
        | StatusLineItem::ProjectRoot
        | StatusLineItem::Hostname
        | StatusLineItem::GitBranch
        | StatusLineItem::McpServers
        | StatusLineItem::PullRequestNumber
        | StatusLineItem::BranchChanges
        | StatusLineItem::Status
        | StatusLineItem::Permissions
        | StatusLineItem::ApprovalMode
        | StatusLineItem::ContextRemaining
        | StatusLineItem::ContextUsed
        | StatusLineItem::FiveHourLimit
        | StatusLineItem::WeeklyLimit
        | StatusLineItem::CodexVersion
        | StatusLineItem::ContextWindowSize
        | StatusLineItem::SessionId
        | StatusLineItem::FastMode
        | StatusLineItem::RawOutput
        | StatusLineItem::ThreadTitle
        | StatusLineItem::ThreadName
        | StatusLineItem::WorkspaceHeadline
        | StatusLineItem::TaskProgress => 5,
    });

    let mut rows = Vec::new();
    if let Some(line) = status_line_from_segments(identity, use_theme_colors) {
        rows.push(line);
    }
    if let Some(line) = status_dashboard_usage_line(&live_usage, use_theme_colors) {
        rows.push(line);
    }
    if let Some(line) = status_line_from_segments(tokens, use_theme_colors) {
        rows.push(line);
    }
    if let Some(line) = status_dashboard_mcp_line(mcp, use_theme_colors) {
        rows.push(line);
    }
    rows
}

fn status_dashboard_mcp_line(
    mut segments: Vec<(StatusLineItem, String)>,
    use_theme_colors: bool,
) -> Option<Line<'static>> {
    if segments.is_empty() {
        return None;
    }

    segments.sort_by(|(_, left), (_, right)| left.cmp(right));
    let failed = segments
        .iter()
        .any(|(_, value)| mcp_status_is_failure(value));
    if failed {
        status_line_from_segments_with_resolver(segments, use_theme_colors, |_| {
            foreground_style_for_scopes(StatusLineAccent::Warning.scopes())
        })
    } else {
        status_line_from_segments(segments, use_theme_colors)
    }
}

fn mcp_status_is_failure(value: &str) -> bool {
    value.ends_with(" fail") || value.ends_with(" failed")
}

fn status_dashboard_usage_line(
    segments: &[(StatusLineItem, String)],
    use_theme_colors: bool,
) -> Option<Line<'static>> {
    let context_used = segments
        .iter()
        .find(|(item, _)| *item == StatusLineItem::ContextUsed)
        .and_then(|(_, value)| percent_before(value, "% used"));
    let context_left = segments
        .iter()
        .find(|(item, _)| *item == StatusLineItem::ContextRemaining)
        .and_then(|(_, value)| percent_before(value, "% left"));
    let context_used = context_used.or_else(|| context_left.map(|left| 100 - left));

    let mut spans = Vec::new();
    if let Some(used) = context_used {
        push_usage_meter(
            &mut spans,
            "Context",
            used,
            context_left.unwrap_or(100 - used),
            None,
            context_usage_accent(used),
            use_theme_colors,
        );
    }

    for (item, value) in segments {
        if !matches!(
            item,
            StatusLineItem::FiveHourLimit | StatusLineItem::WeeklyLimit
        ) {
            continue;
        }
        let Some(left) = percent_before(value, "% left") else {
            if !spans.is_empty() {
                spans.push(" │ ".dim());
            }
            spans.push(Span::styled(
                value.clone(),
                accent_style(StatusLineAccent::Limit, use_theme_colors),
            ));
            continue;
        };
        let percent_end = value.find("% left")?;
        let label_end = value[..percent_end].rfind(' ')?;
        let label = value[..label_end].trim();
        let reset = value
            .find(" (reset ")
            .map(|index| value[index..].to_string());
        if !spans.is_empty() {
            spans.push(" │ ".dim());
        }
        push_usage_meter(
            &mut spans,
            label,
            100 - left,
            left,
            reset,
            StatusLineAccent::Limit,
            use_theme_colors,
        );
    }

    if spans.is_empty() {
        status_line_from_segments(segments.iter().cloned(), use_theme_colors)
    } else {
        Some(Line::from(spans))
    }
}

/// Selects a high-visibility accent only after context usage exceeds the
/// configured threshold. The threshold itself remains in the normal state.
fn context_usage_accent(used: i64) -> StatusLineAccent {
    if used > CONTEXT_USAGE_WARNING_THRESHOLD_PERCENT {
        StatusLineAccent::Warning
    } else {
        StatusLineAccent::Usage
    }
}

fn percent_before(value: &str, suffix: &str) -> Option<i64> {
    let end = value.find(suffix)?;
    let digits = value[..end]
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();
    digits.parse::<i64>().ok().map(|value| value.clamp(0, 100))
}

fn push_usage_meter(
    spans: &mut Vec<Span<'static>>,
    label: &str,
    used: i64,
    left: i64,
    reset: Option<String>,
    accent: StatusLineAccent,
    use_theme_colors: bool,
) {
    let style = accent_style(accent, use_theme_colors);
    let filled = (used.clamp(0, 100) as usize * STATUS_DASHBOARD_BAR_WIDTH + 50) / 100;
    let empty = STATUS_DASHBOARD_BAR_WIDTH.saturating_sub(filled);
    spans.push(Span::styled(format!("{label} "), style));
    spans.push(Span::styled("█".repeat(filled), style));
    spans.push(Span::styled("░".repeat(empty), style.dim()));
    spans.push(Span::styled(format!(" {used}% used · {left}% left"), style));
    if let Some(reset) = reset {
        spans.push(Span::styled(reset, style.dim()));
    }
}

fn accent_style(accent: StatusLineAccent, use_theme_colors: bool) -> Style {
    if use_theme_colors {
        soften_status_line_style(
            foreground_style_for_scopes(accent.scopes()).unwrap_or_else(|| accent.fallback_style()),
        )
    } else {
        Style::default().dim()
    }
}

fn status_line_from_segments_with_resolver<I, F>(
    segments: I,
    use_theme_colors: bool,
    theme_style_for_accent: F,
) -> Option<Line<'static>>
where
    I: IntoIterator<Item = (StatusLineItem, String)>,
    F: Fn(StatusLineAccent) -> Option<Style>,
{
    let mut spans = Vec::new();
    for (item, text) in segments {
        if !spans.is_empty() {
            spans.push(STATUS_LINE_SEPARATOR.dim());
        }
        let style = if use_theme_colors {
            let accent = StatusLineAccent::for_item(item);
            soften_status_line_style(
                theme_style_for_accent(accent).unwrap_or_else(|| accent.fallback_style()),
            )
        } else {
            Style::default().dim()
        };
        let style = if item == StatusLineItem::PullRequestNumber {
            style.underlined()
        } else {
            style
        };
        spans.push(Span::styled(text, style));
    }

    (!spans.is_empty()).then(|| Line::from(spans))
}

fn soften_status_line_style(mut style: Style) -> Style {
    if let Some(fg) = style.fg {
        style.fg = Some(soften_status_line_color(fg));
    }
    style
}

#[allow(clippy::disallowed_methods)]
fn soften_status_line_color(color: Color) -> Color {
    match color {
        Color::Rgb(r, g, b) => {
            let luma = weighted_luma(r, g, b);
            Color::Rgb(
                soften_rgb_channel(r, luma),
                soften_rgb_channel(g, luma),
                soften_rgb_channel(b, luma),
            )
        }
        Color::LightRed => Color::Red,
        Color::LightGreen => Color::Green,
        Color::LightYellow => Color::Yellow,
        Color::LightBlue => Color::Blue,
        Color::LightMagenta => Color::Magenta,
        Color::LightCyan => Color::Cyan,
        Color::White => Color::Gray,
        Color::Reset
        | Color::Black
        | Color::Red
        | Color::Green
        | Color::Yellow
        | Color::Blue
        | Color::Magenta
        | Color::Cyan
        | Color::Gray
        | Color::DarkGray
        | Color::Indexed(_) => color,
    }
}

fn weighted_luma(r: u8, g: u8, b: u8) -> u16 {
    (77 * u16::from(r) + 150 * u16::from(g) + 29 * u16::from(b)) / 256
}

fn soften_rgb_channel(channel: u8, luma: u16) -> u8 {
    let channel = u16::from(channel);
    let softened = (channel * STATUS_LINE_COLOR_SATURATION_PERCENT
        + luma * (100 - STATUS_LINE_COLOR_SATURATION_PERCENT)
        + 50)
        / 100;

    ((softened * STATUS_LINE_COLOR_BRIGHTNESS_PERCENT + 50) / 100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use ratatui::style::Modifier;

    fn line_text(line: &Line<'static>) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect::<String>()
    }

    #[test]
    fn status_line_segments_preserve_order_and_plain_text() {
        let line = status_line_from_segments_with_resolver(
            [
                (StatusLineItem::ModelName, "gpt-5".to_string()),
                (StatusLineItem::CurrentDir, "/repo".to_string()),
                (StatusLineItem::GitBranch, "main".to_string()),
            ],
            /*use_theme_colors*/ true,
            |_| None,
        )
        .expect("status line");

        assert_eq!(line_text(&line), "gpt-5 · /repo · main");
        assert_eq!(line.spans[0].style.fg, Some(Color::Cyan));
        assert!(!line.spans[0].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(line.spans[2].style.fg, Some(Color::Green));
        assert!(!line.spans[2].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(line.spans[4].style.fg, Some(Color::Magenta));
        assert!(!line.spans[4].style.add_modifier.contains(Modifier::DIM));
    }

    #[test]
    fn status_line_segments_dim_separators_and_use_theme_styles_first() {
        let line = status_line_from_segments_with_resolver(
            [
                (StatusLineItem::ModelName, "gpt-5".to_string()),
                (StatusLineItem::ContextUsed, "Context 12% used".to_string()),
            ],
            /*use_theme_colors*/ true,
            |accent| match accent {
                StatusLineAccent::Model => Some(Style::default().red()),
                _ => None,
            },
        )
        .expect("status line");

        assert_eq!(line.spans[0].style.fg, Some(Color::Red));
        assert!(!line.spans[0].style.add_modifier.contains(Modifier::DIM));
        assert!(line.spans[1].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(line.spans[2].style.fg, Some(Color::Green));
        assert!(!line.spans[2].style.add_modifier.contains(Modifier::DIM));
    }

    #[test]
    fn thread_usage_items_share_an_accent_and_dim_separator() {
        let line = status_line_from_segments_with_resolver(
            [
                (StatusLineItem::ThreadCredits, "5.2 credits".to_string()),
                (StatusLineItem::EstimatedThreadCost, "~$0.21".to_string()),
            ],
            /*use_theme_colors*/ true,
            |_| None,
        )
        .expect("thread usage status line");

        assert_eq!(line_text(&line), "5.2 credits · ~$0.21");
        assert_eq!(line.spans[0].style, line.spans[2].style);
        assert!(line.spans[1].style.add_modifier.contains(Modifier::DIM));
    }

    #[test]
    #[allow(clippy::disallowed_methods)]
    fn status_line_segments_soften_rgb_theme_styles_without_dimming_text() {
        let line = status_line_from_segments_with_resolver(
            [(StatusLineItem::ModelName, "gpt-5".to_string())],
            /*use_theme_colors*/ true,
            |_| Some(Style::default().fg(Color::Rgb(255, 0, 0))),
        )
        .expect("status line");

        assert_eq!(line.spans[0].style.fg, Some(Color::Rgb(228, 11, 11)));
        assert!(!line.spans[0].style.add_modifier.contains(Modifier::DIM));
    }

    #[test]
    fn status_line_segments_can_disable_theme_colors() {
        let line = status_line_from_segments_with_resolver(
            [
                (StatusLineItem::ModelName, "gpt-5".to_string()),
                (StatusLineItem::ContextUsed, "Context 12% used".to_string()),
            ],
            /*use_theme_colors*/ false,
            |_| Some(Style::default().red()),
        )
        .expect("status line");

        assert_eq!(line_text(&line), "gpt-5 · Context 12% used");
        assert_eq!(line.spans[0].style.fg, None);
        assert!(line.spans[0].style.add_modifier.contains(Modifier::DIM));
        assert!(line.spans[1].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(line.spans[2].style.fg, None);
        assert!(line.spans[2].style.add_modifier.contains(Modifier::DIM));
    }

    #[test]
    fn pull_request_number_uses_link_style() {
        let line = status_line_from_segments_with_resolver(
            [(StatusLineItem::PullRequestNumber, "PR #20252".to_string())],
            /*use_theme_colors*/ false,
            |_| None,
        )
        .expect("status line");

        assert_eq!(line.spans[0].style.fg, None);
        assert!(line.spans[0].style.add_modifier.contains(Modifier::DIM));
        assert!(
            line.spans[0]
                .style
                .add_modifier
                .contains(Modifier::UNDERLINED)
        );
    }

    #[test]
    fn status_line_segments_return_none_when_empty() {
        assert_eq!(
            status_line_from_segments_with_resolver(
                Vec::<(StatusLineItem, String)>::new(),
                /*use_theme_colors*/ true,
                |_| None,
            ),
            None
        );
    }

    #[test]
    fn status_dashboard_groups_identity_usage_and_tokens() {
        let lines = status_dashboard_from_segments(
            [
                (
                    StatusLineItem::ModelWithReasoning,
                    "gpt-5.6-sol low".to_string(),
                ),
                (StatusLineItem::CurrentDir, "~/src".to_string()),
                (
                    StatusLineItem::ContextWindowSize,
                    "(258.4K context)".to_string(),
                ),
                (StatusLineItem::ContextUsed, "Context 26% used".to_string()),
                (
                    StatusLineItem::ContextRemaining,
                    "Context 74% left".to_string(),
                ),
                (
                    StatusLineItem::FiveHourLimit,
                    "5h awaiting data".to_string(),
                ),
                (
                    StatusLineItem::WeeklyLimit,
                    "weekly 90% left (reset Aug 11, 19:10)".to_string(),
                ),
                (
                    StatusLineItem::UsedTokens,
                    "Current tokens 50.3K".to_string(),
                ),
                (
                    StatusLineItem::TotalInputTokens,
                    "Total input 185K".to_string(),
                ),
                (
                    StatusLineItem::TotalOutputTokens,
                    "Total output 3.7K".to_string(),
                ),
                (StatusLineItem::ThreadCredits, "12 credits".to_string()),
                (
                    StatusLineItem::EstimatedThreadCost,
                    "$0.42 estimated".to_string(),
                ),
                (StatusLineItem::McpServers, "go-review".to_string()),
            ],
            /*use_theme_colors*/ true,
        );

        assert_eq!(
            lines.iter().map(line_text).collect::<Vec<_>>(),
            vec![
                "gpt-5.6-sol low · (258.4K context) · ~/src",
                "Context ███░░░░░░░ 26% used · 74% left │ 5h awaiting data │ weekly █░░░░░░░░░ 10% used · 90% left (reset Aug 11, 19:10)",
                "Current tokens 50.3K · Total input 185K · Total output 3.7K · 12 credits · $0.42 estimated",
                "go-review",
            ]
        );
    }

    #[test]
    fn context_usage_warning_starts_above_sixty_percent() {
        assert_eq!(context_usage_accent(60), StatusLineAccent::Usage);
        assert_eq!(context_usage_accent(61), StatusLineAccent::Warning);
        assert_eq!(context_usage_accent(100), StatusLineAccent::Warning);

        let warning_line = status_dashboard_usage_line(
            &[
                (StatusLineItem::ContextUsed, "Context 61% used".to_string()),
                (
                    StatusLineItem::ContextRemaining,
                    "Context 39% left".to_string(),
                ),
            ],
            /*use_theme_colors*/ true,
        )
        .expect("context usage line");
        insta::assert_debug_snapshot!("context_usage_warning_style", warning_line);
    }
}
