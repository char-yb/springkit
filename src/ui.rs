//! Rendering only. All input and I/O stay outside the view.
mod panes;
pub(crate) mod source;
mod targets;
use crate::app::Key;
pub use targets::Targets;
mod review;
use crate::app::{App, Mode, Source};
use crate::domain::Setting;
use panes::{dependencies, project};
use ratatui::style::Styled;
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph, Wrap},
};
use review::review;
use unicode_width::UnicodeWidthStr;

const GREEN: Color = Color::LightGreen;
const ACCENT: Color = Color::LightCyan;
const MUTED: Color = Color::Gray;

pub fn small(area: Rect) -> bool {
    area.width < 40 || area.height < 12
}

fn panel(title: String, active: bool) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if active { ACCENT } else { Color::DarkGray })
        .title(
            format!(" {title} ")
                .bold()
                .fg(if active { ACCENT } else { MUTED }),
        )
}

fn line(frame: &mut Frame, area: Rect, y: u16, text: impl Into<Line<'static>>) {
    if y < area.height {
        frame.render_widget(text.into(), Rect::new(area.x, area.y + y, area.width, 1));
    }
}

fn focus(active: bool) -> Style {
    if active {
        Style::new().bg(ACCENT).fg(Color::Black).bold()
    } else {
        Style::default()
    }
}

pub fn message(frame: &mut Frame, title: &str, body: &str) {
    message_in(frame, frame.area(), title, body);
}

// Spring leaf in Unicode Braille cells (two columns of four dots each).
const LEAF: [&str; 4] = ["⠀⣠⣶⣿⣿⣿⠶⠐⣇", "⣼⡿⠛⠉⠉⠀⢀⠔⢹", "⢻⣇⣀⡤⠔⠊⠁⢀⣼", "⠀⠙⠤⣶⣶⣶⠾⠛⠁"];
const SMALL_LEAF: [&str; 2] = ["⣰⠾⠛⢓⢾", "⠙⢦⣮⡥⠞"];

fn draw_header(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    logo: &[&'static str],
    targets: &mut Targets,
) {
    let offset = if logo.is_empty() {
        line(frame, area, 0, " SpringKit ".black().bg(GREEN).bold());
        12
    } else {
        for (y, row) in logo.iter().enumerate() {
            line(frame, area, y as u16, format!(" {row}").fg(GREEN));
        }
        logo[0].width() as u16 + 3
    };
    let text = Rect::new(area.x + offset, area.y, area.width - offset, area.height);
    let label_row = area.height / 2;
    if !logo.is_empty() {
        line(
            frame,
            text,
            label_row - 1,
            Line::from(vec![
                "SpringKit".fg(GREEN).bold(),
                concat!("  v", env!("CARGO_PKG_VERSION")).fg(MUTED),
            ]),
        );
    }
    let count = format!("  {} selected", app.draft.selected.len());
    let available = text.width as usize - count.width();
    let destination = app.destination().display().to_string();
    let label = if destination.width() > available {
        format!("…{}", tail(&destination, available - 1))
    } else {
        destination
    };
    if matches!(app.mode, Mode::Browse | Mode::Sources(_) | Mode::Review) {
        targets.add(
            Rect::new(text.x, text.y + label_row, label.width() as u16, 1),
            Key::Char('p'),
        );
    }
    line(
        frame,
        text,
        label_row,
        Line::from(vec![label.bold(), count.fg(GREEN)]),
    );
}

pub fn draw(frame: &mut Frame, app: &App, targets: &mut Targets) -> usize {
    *targets = Targets::default();
    use Key::*;
    let mut scroll = app.scroll;
    let area = frame.area();
    if small(area) {
        message(frame, "Resize", "Resize to 40 × 12 or larger. Ctrl+C quit");
        return scroll;
    }
    let logo: &[&str] = match area.height {
        22.. => &LEAF,
        14.. => &SMALL_LEAF,
        _ => &[],
    };
    let [header, body, status, help] = Layout::vertical([
        Constraint::Length(logo.len().max(1) as u16),
        Constraint::Min(6),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .areas(area);
    draw_header(frame, header, app, logo, targets);
    if matches!(app.mode, Mode::Choose | Mode::Review | Mode::Consent) {
        targets.wheel(body, Up, Down);
    }
    // Keep Generate away from the Review click target to avoid double-click generation.
    let help = match app.mode {
        Mode::Browse
        | Mode::Sources(_)
        | Mode::Edit
        | Mode::Choose
        | Mode::Search
        | Mode::Folder { .. } => {
            let label = " Ctrl+R Review ";
            let [hints, button] = Layout::horizontal([
                Constraint::Fill(1),
                Constraint::Length(label.width() as u16),
            ])
            .areas(help);
            line(frame, button, 0, label.black().bg(ACCENT).bold());
            targets.add(button, Review);
            hints
        }
        Mode::Review => {
            let label = " Enter/G Generate ";
            let [button, hints] = Layout::horizontal([
                Constraint::Length(label.width() as u16),
                Constraint::Fill(1),
            ])
            .areas(help);
            let color = if app.blocker().is_none() {
                targets.add(button, Enter);
                GREEN
            } else {
                Color::DarkGray
            };
            line(frame, button, 0, label.black().bg(color).bold());
            hints
        }
        _ => help,
    };
    let hint = match app.mode {
        Mode::Folder { .. } => {
            let block = panel("Parent folder".into(), true);
            let inner = block.inner(body);
            frame.render_widget(block, body);
            let value = targets.editor(inner.rows().next().unwrap(), &app.input, app.cursor);
            line(
                frame,
                inner,
                0,
                if app.input.is_empty() {
                    "▏Current folder (.)".fg(MUTED)
                } else {
                    value.set_style(focus(true))
                },
            );
            line(frame, inner, 2, "Project destination".fg(GREEN));
            let preview = std::path::Path::new(if app.input.is_empty() {
                "."
            } else {
                &app.input
            })
            .join(app.draft.get(Setting::ArtifactId));
            let preview = preview.display().to_string();
            let rows = inner.height - 3;
            let limit = usize::from(inner.width - 1) * usize::from(rows);
            let text = if preview.width() > limit {
                format!("…{}", tail(&preview, limit - 1))
            } else {
                preview
            };
            frame.render_widget(
                Paragraph::new(text).wrap(Wrap { trim: false }),
                Rect::new(inner.x, inner.y + 3, inner.width, rows),
            );
            if help.width < 38 {
                "Tab Pick  Enter  Esc"
            } else {
                "Tab Browse   Enter Apply   Esc Cancel"
            }
        }
        Mode::Consent => {
            scroll = review(frame, body, app);
            "↑↓ More   N/Esc Cancel   Y Save anyway"
        }
        Mode::Checking => {
            message_in(
                frame,
                body,
                "Checking dependencies",
                "Checking versions and advisories before saving...",
            );
            "Esc Cancel"
        }
        Mode::Generating => {
            message_in(
                frame,
                body,
                "Generating",
                "Waiting for Spring Initializr...",
            );
            "Esc Cancel"
        }
        Mode::Discard => {
            message_in(
                frame,
                body,
                "Discard changes?",
                "Your edited settings and dependency selections will be lost.",
            );
            "Enter Discard   Esc Keep editing"
        }
        Mode::Failed => {
            targets.wheel(body, Up, Down);
            let content = Paragraph::new(app.failure.as_str())
                .block(panel("Generation failed".into(), true))
                .wrap(Wrap { trim: true });
            scroll = scroll.min(
                content
                    .line_count(body.width)
                    .saturating_sub(body.height as usize),
            );
            frame.render_widget(content.scroll((scroll as u16, 0)), body);
            "Enter Retry   Esc Back   ↑↓ Scroll"
        }
        Mode::Review => {
            scroll = review(frame, body, app);
            if help.width < 41 {
                "  P Dir  S Preset  Esc"
            } else {
                "  P Folder  S Preset  ↑↓ Scroll  Esc Back"
            }
        }
        Mode::Choose => {
            let field = &app.draft.fields[app.row];
            let block = panel(field.label.into(), true);
            let inner = block.inner(body);
            frame.render_widget(block, body);
            let start = app.choice.saturating_sub(inner.height as usize - 1);
            for (i, v) in field
                .choices
                .iter()
                .enumerate()
                .skip(start)
                .take(inner.height as usize)
            {
                targets.add(
                    Rect::new(inner.x, inner.y + (i - start) as u16, inner.width, 1),
                    Choice(i),
                );
                let marker = if v.id == field.value { "●" } else { " " };
                let mut label = format!(" {marker} {}", v.name);
                if !v.name.eq_ignore_ascii_case(&v.id) {
                    label.push_str("   ");
                    label.push_str(&v.id);
                }
                line(
                    frame,
                    inner,
                    (i - start) as u16,
                    label.set_style(focus(i == app.choice)),
                );
            }
            if help.width < 35 {
                "↑↓ Move  Enter  Esc"
            } else {
                "↑↓ Move   Enter Apply   Esc Cancel"
            }
        }
        _ => {
            if body.width >= 88 {
                let [left, right] =
                    Layout::horizontal([Constraint::Percentage(46), Constraint::Percentage(54)])
                        .areas(body);
                project(frame, left, app, targets);
                dependencies(frame, right, app, targets);
            } else if app.dependencies_focused {
                dependencies(frame, body, app, targets);
            } else {
                project(frame, body, app, targets);
            }
            match app.mode {
                Mode::Sources(_) => "←→ Pick  Enter Open  ↑",
                Mode::Edit if app.draft.fields[app.row].key == Setting::PackageName => {
                    if help.width < 36 {
                        "Enter Next  Esc Cancel"
                    } else {
                        "Enter → Dependencies   Esc Cancel"
                    }
                }
                Mode::Edit if help.width < 35 => "Enter Apply  Esc Cancel",
                Mode::Edit => "←→ Move   Enter Apply   Esc Cancel",
                Mode::Search if help.width < 31 => "Enter Results  Esc Clear",
                Mode::Search => "Enter Show results   Esc Clear",
                _ if app.dependencies_focused && help.width >= 61 => {
                    "Space Pick  / Find  Enter Review  ← Project  Esc Clear / Exit"
                }
                _ if app.dependencies_focused && help.width < 41 => "Space Pick  / Find  ←",
                _ if app.dependencies_focused => "Space Pick  / Find  Enter Review  ← Back",
                _ if help.width < 39 => "Enter Edit  → Next  Esc",
                _ if help.width < 65 => "Enter Edit  P Folder  → Next  Esc Quit",
                _ => "↑↓ Move  Enter Edit  P Folder  → Dependencies  / Find  Esc Quit",
            }
        }
    };
    let selected = &app.draft.fields[app.row];
    let error = if app.dependencies_focused {
        None
    } else {
        app.draft
            .error(selected)
            .map(|s| format!("{}: {s}", selected.label))
    }
    .or_else(|| app.blocker());
    let note = if matches!(app.mode, Mode::Folder { .. }) {
        if let Some(error) = &app.folder_error {
            error.clone().fg(Color::LightYellow)
        } else {
            "Type a path or press Tab to browse. Ctrl+U clears the field.".fg(MUTED)
        }
    } else if app.mode == Mode::Consent {
        "Accept the risks and save this project? Default: No".fg(Color::LightYellow)
    } else if matches!(
        app.mode,
        Mode::Checking | Mode::Generating | Mode::Failed | Mode::Discard | Mode::Choose
    ) {
        Span::default()
    } else if let Some(text) = &app.preset_notice {
        text.as_str().fg(GREEN)
    } else if let Some(ref e) = error {
        e.as_str().fg(Color::LightYellow)
    } else if app.mode == Mode::Edit {
        "Ctrl+U Clear   Home / End Jump".into()
    } else if app.mode == Mode::Review {
        "Check packages via Maven Central, deps.dev and OSV before saving.".fg(GREEN)
    } else if app.mode == Mode::Search {
        "←→ Move   ↓ Results   Ctrl+U Clear".fg(MUTED)
    } else if app.dependencies_focused {
        "↑↓ Move   Tab Project   → Review".fg(MUTED)
    } else if matches!(selected.key, Setting::Name | Setting::PackageName) {
        "R Reset to automatic value".fg(MUTED)
    } else {
        "Tab Dependencies   / Search   Esc Quit".fg(MUTED)
    };
    if app.mode == Mode::Search && error.is_none() {
        targets.labels(
            status,
            &note.content,
            &[
                ("←", Left),
                ("→", Right),
                ("↓ Results", Down),
                ("Ctrl+U Clear", Clear),
            ],
        );
    }
    if app.mode == Mode::Edit && error.is_none() {
        targets.labels(
            status,
            &note.content,
            &[("Ctrl+U Clear", Clear), ("Home", Home), ("End", End)],
        );
    }
    if matches!(app.mode, Mode::Browse) && error.is_none() {
        targets.labels(
            status,
            &note.content,
            &[
                ("↑", Up),
                ("↓", Down),
                ("Tab Project", Tab),
                ("Tab Dependencies", Tab),
                ("/ Search", Char('/')),
                ("Esc Quit", Esc),
                ("→ Review", Right),
                ("R Reset", Char('r')),
            ],
        );
    }
    targets.shortcuts(help, hint);
    if matches!(app.mode, Mode::Browse | Mode::Sources(_) | Mode::Review) {
        let [info, actions] = Layout::vertical([Constraint::Length(1); 2]).areas(status);
        let buttons = "I Import project   T Team templates";
        targets.labels(
            actions,
            buttons,
            &[
                ("I Import project", Char('i')),
                ("T Team templates", Char('t')),
            ],
        );
        let style = |source| {
            if app.mode == Mode::Sources(source) {
                focus(true)
            } else {
                Style::new().fg(ACCENT).bold()
            }
        };
        line(
            frame,
            actions,
            0,
            Line::from(vec![
                "I Import project".set_style(style(Source::Project)),
                "   ".into(),
                "T Team templates".set_style(style(Source::Templates)),
            ]),
        );
        frame.render_widget(Paragraph::new(note), info);
    } else {
        frame.render_widget(Paragraph::new(note).wrap(Wrap { trim: true }), status);
    }
    line(frame, help, 0, hint.bold().fg(ACCENT));
    scroll
}

fn message_in(frame: &mut Frame, area: Rect, title: &str, body: &str) {
    frame.render_widget(
        Paragraph::new(body)
            .block(panel(title.into(), true))
            .wrap(Wrap { trim: true }),
        area,
    );
}

fn tail(text: &str, max: usize) -> &str {
    let mut width = 0;
    for (i, c) in text.char_indices().rev() {
        width += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if width > max {
            return &text[i + c.len_utf8()..];
        }
    }
    text
}
