use super::*;
use crate::{
    app::{Key::*, Source},
    runtime::source::{Browser, Preview, Row},
};

pub(crate) fn draw(
    frame: &mut Frame,
    targets: &mut Targets,
    browser: &Browser,
    loading: bool,
    preview: Option<&Preview>,
    scroll: usize,
) -> usize {
    *targets = Targets::default();
    let area = frame.area();
    if small(area) {
        message(frame, "Resize", "Resize to 40 × 12 or larger. Ctrl+C quit");
        return scroll;
    }
    let [tabs, path, body, note, help] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .areas(area);
    let project = browser.kind == Source::Project;
    let [left, right] =
        Layout::horizontal([Constraint::Length(20), Constraint::Fill(1)]).areas(tabs);
    line(
        frame,
        left,
        0,
        " I Import project ".set_style(focus(project)),
    );
    line(
        frame,
        right,
        0,
        " T Team templates ".set_style(focus(!project)),
    );
    let dir = browser.root.display().to_string();
    line(
        frame,
        path,
        0,
        tail(&dir, path.width as usize).to_owned().fg(MUTED),
    );
    let mut start = 0;
    let hint = if loading {
        message_in(
            frame,
            body,
            "Loading settings",
            "Reading settings for preview...",
        );
        "Esc Cancel"
    } else if let Some(data) = preview {
        let mut lines = Vec::new();
        for field in &data.draft.fields {
            let value = field
                .choices
                .iter()
                .find(|v| v.id == field.value)
                .map_or(field.value.as_str(), |v| v.name.as_str());
            lines.push(format!("{:12}  {}", field.label, value));
        }
        lines.push(format!(
            "Dependencies  {}",
            data.draft
                .selected
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
        if !data.docker.is_empty() {
            lines.push(format!("Docker (optional)  {}", data.docker.join(", ")));
        }
        lines.extend(data.notes.iter().cloned());
        let title = match browser.rows.get(browser.index) {
            Some(Row::Template(name)) => format!("Preview settings · {name}"),
            _ => "Preview settings".to_owned(),
        };
        let content = Paragraph::new(lines.join("\n"))
            .block(panel(title, true))
            .wrap(Wrap { trim: false });
        start = scroll.min(
            content
                .line_count(body.width)
                .saturating_sub(body.height as usize),
        );
        frame.render_widget(content.scroll((start as u16, 0)), body);
        targets.wheel(body, Up, Down);
        line(
            frame,
            note,
            0,
            "Apply to draft only. No files written.".fg(GREEN),
        );
        if !data.notes.is_empty() {
            line(
                frame,
                note,
                1,
                format!("Import notes at end: {}", data.notes.len()).fg(Color::LightYellow),
            );
        }
        "Enter Apply   ↑↓ Scroll   Esc Back"
    } else {
        targets.labels(
            left,
            " I Import project ",
            &[(" I Import project ", Char('i'))],
        );
        targets.labels(
            right,
            " T Team templates ",
            &[(" T Team templates ", Char('t'))],
        );
        let title = if project {
            "Choose a Maven or Gradle module"
        } else {
            "Team templates · .springkit/templates"
        };
        let block = panel(title.into(), true);
        let inner = block.inner(body);
        frame.render_widget(block, body);
        targets.wheel(body, Up, Down);
        let offset = browser.index.saturating_sub(inner.height as usize - 1);
        for (i, row) in browser
            .rows
            .iter()
            .enumerate()
            .skip(offset)
            .take(inner.height as usize)
        {
            let label = match row {
                Row::Current => "Preview this project".to_string(),
                Row::Folder(path) if browser.root.parent() == Some(path.as_path()) => "../".into(),
                Row::Folder(path) => format!("{}/", path.file_name().unwrap().to_string_lossy()),
                Row::Template(name) => format!("Template   {name}"),
            };
            let y = (i - offset) as u16;
            let selected = i == browser.index;
            targets.add(Rect::new(inner.x, inner.y + y, inner.width, 1), Choice(i));
            line(
                frame,
                inner,
                y,
                format!("{} {label}", if selected { "›" } else { " " }).set_style(focus(selected)),
            );
        }
        if browser.notice.is_empty() {
            let text = if project {
                "Open a folder, then preview the project."
            } else {
                "Choose a template or open a folder."
            };
            line(frame, note, 0, text.fg(MUTED));
        } else {
            frame.render_widget(
                Paragraph::new(browser.notice.as_str())
                    .fg(Color::LightYellow)
                    .wrap(Wrap { trim: true }),
                note,
            );
        }
        "←→ Tabs  ↑↓ Move  Enter Open  Esc Back"
    };
    targets.shortcuts(help, hint);
    line(frame, help, 0, hint.fg(ACCENT).bold());
    start
}
