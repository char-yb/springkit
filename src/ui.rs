//! Rendering only. All input and I/O stay outside the view.
mod panes;
mod review;
use crate::app::{App, Mode};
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

fn draw_header(frame: &mut Frame, area: Rect, app: &App, logo: &[&'static str]) {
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
    line(
        frame,
        text,
        label_row,
        Line::from(vec![label.bold(), count.fg(GREEN)]),
    );
}

pub fn draw(frame: &mut Frame, app: &App) -> usize {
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
    draw_header(frame, header, app, logo);
    let hint = match app.mode {
        Mode::Folder { .. } => {
            let block = panel("Parent folder".into(), true);
            let inner = block.inner(body);
            frame.render_widget(block, body);
            let before = tail(&app.input[..app.cursor], inner.width as usize - 2);
            line(
                frame,
                inner,
                0,
                if app.input.is_empty() {
                    "▏Current folder (.)".fg(MUTED)
                } else {
                    format!("{before}▏{}", &app.input[app.cursor..]).set_style(focus(true))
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
            "Tab Browse   Enter Apply   Esc Cancel"
        }
        Mode::Consent => {
            scroll = review(frame, body, app);
            "Y Save anyway   N/Esc Cancel   ↑↓ More"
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
            message_in(frame, body, "Generation failed", &app.failure);
            "Enter Retry   Esc Back"
        }
        Mode::Review => {
            scroll = review(frame, body, app);
            if app.blocker().is_some() {
                "P Folder   ↑↓ Scroll   Esc Back"
            } else {
                "Enter Generate  P Folder  ↑↓ More  Esc"
            }
        }
        Mode::Choose => {
            let field = &app.draft.fields[app.row];
            let block = panel(field.label.into(), true);
            let inner = block.inner(body);
            frame.render_widget(block, body);
            let start = app.choice.saturating_sub(inner.height as usize - 1);
            for (i, v) in field.choices.iter().enumerate().skip(start) {
                line(
                    frame,
                    inner,
                    (i - start) as u16,
                    format!(
                        " {} {}   {}",
                        if v.id == field.value { "●" } else { " " },
                        v.name,
                        v.id
                    )
                    .set_style(focus(i == app.choice)),
                );
            }
            "↑↓ Move   Enter Apply   Esc Cancel"
        }
        _ => {
            if body.width >= 88 {
                let [left, right] =
                    Layout::horizontal([Constraint::Percentage(46), Constraint::Percentage(54)])
                        .areas(body);
                project(frame, left, app);
                dependencies(frame, right, app);
            } else if app.dependencies_focused {
                dependencies(frame, body, app);
            } else {
                project(frame, body, app);
            }
            match app.mode {
                Mode::Edit => "←→ Move   Enter Apply   Esc Cancel",
                Mode::Search => "Enter Show results   Esc Clear",
                _ if app.dependencies_focused => "Space Pick  / Find  Enter Review  Tab",
                _ if area.width < 72 => "↑↓ Move  Enter Edit  P Folder  Tab Next",
                _ => "↑↓ Move  ←→ Change  Enter Edit  P Folder  Tab Dependencies  / Find",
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
        Mode::Checking | Mode::Generating | Mode::Failed | Mode::Discard
    ) {
        Span::default()
    } else if let Some(e) = error {
        e.fg(Color::LightYellow)
    } else if app.mode == Mode::Edit {
        "Ctrl+U Clear   Home / End Jump".into()
    } else if app.mode == Mode::Review {
        "Check packages via Maven Central, deps.dev and OSV before saving.".fg(GREEN)
    } else if app.dependencies_focused {
        "↑↓ Move   Tab Project   Esc Clear / Exit".fg(MUTED)
    } else if matches!(selected.key, Setting::Name | Setting::PackageName) {
        "R Reset to automatic value".fg(MUTED)
    } else {
        "Tab Dependencies   / Search   Esc Quit".fg(MUTED)
    };
    frame.render_widget(Paragraph::new(note).wrap(Wrap { trim: true }), status);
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
