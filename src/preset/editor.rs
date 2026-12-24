use super::{Preset, json};
use crate::{
    app::{Key::*, edit_text},
    terminal::{Input, Screen, input},
    ui,
};
use anyhow::Result;
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph, Wrap},
};

const FIELDS: [(&str, &str); 9] = [
    ("Preset name", "e.g. my-backend"),
    ("Build", "maven, gradle or gradle-kotlin"),
    ("Language", "java, kotlin or groovy"),
    ("Java", "LTS version, e.g. 21"),
    ("Spring Boot", "Exact version or blank for default"),
    ("Group", "e.g. dev.example"),
    ("Package", "Blank follows group and artifact"),
    ("Dependencies", "IDs separated by commas, e.g. web,data-jpa"),
    ("Docker", "e.g. postgres:15432,redis"),
];

fn settings(rows: &[String]) -> Preset {
    let field = |i: usize| (!rows[i].trim().is_empty()).then(|| rows[i].trim().to_owned());
    let list = |i: usize| {
        field(i)
            .map(|s| s.split(',').map(|v| v.trim().to_owned()).collect())
            .unwrap_or_default()
    };
    Preset {
        build: field(0),
        language: field(1),
        java: field(2),
        boot: field(3),
        group: field(4),
        package: field(5),
        dependencies: list(6),
        docker: list(7),
    }
}

pub(super) fn run(
    screen: &mut Screen,
    name: Option<&str>,
    base: Preset,
    destination: super::Destination,
) -> Result<Option<String>> {
    let first = usize::from(name.is_some());
    let mut rows = [
        name.unwrap_or_default().to_owned(),
        base.build.unwrap_or_default(),
        base.language.unwrap_or_default(),
        base.java.unwrap_or_default(),
        base.boot.unwrap_or_default(),
        base.group.unwrap_or_default(),
        base.package.unwrap_or_default(),
        base.dependencies.join(","),
        base.docker.join(","),
    ];
    let mut row = first;
    let mut editor: Option<String> = None;
    let mut cursor = 0;
    let mut error = String::new();
    let mut preview = String::new();
    let mut scroll = 0usize;
    loop {
        let mut targets = ui::Targets::default();
        let mut small = false;
        screen.draw(|frame| {
            let area = frame.area();
            small = ui::small(area);
            if small {
                ui::message(frame, "Resize", "Minimum 40 × 12. Esc cancels.");
                return;
            }
            let [body, note, help] = Layout::vertical([
                Constraint::Min(8),
                Constraint::Length(2),
                Constraint::Length(1),
            ])
            .areas(area);
            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Color::LightCyan)
                .title(format!(" SpringKit · Preset · {} ", name.unwrap_or("New")));
            let inner = block.inner(body);
            frame.render_widget(block, body);
            if editor.is_none() {
                targets.wheel(body, Up, Down);
            }
            let (hint, info) = if !preview.is_empty() {
                let text = Paragraph::new(preview.as_str()).wrap(Wrap { trim: false });
                scroll = scroll.min(
                    text.line_count(inner.width)
                        .saturating_sub(inner.height as usize),
                );
                frame.render_widget(text.scroll((scroll as u16, 0)), inner);
                (
                    "Y Save  Esc Back  ↑↓ Scroll",
                    "Review the settings before saving.",
                )
            } else {
                let start = first.max(row.saturating_sub(inner.height as usize - 1));
                for (rect, (i, value)) in inner.rows().zip(rows.iter().enumerate().skip(start)) {
                    let active = i == row;
                    let display = if active && let Some(input) = &editor {
                        targets.editor(
                            Rect::new(rect.x + 16, rect.y, rect.width - 16, 1),
                            input,
                            cursor,
                        )
                    } else if value.is_empty() {
                        "—".into()
                    } else {
                        value.clone()
                    };
                    if editor.is_none() {
                        targets.add(rect, Field(i));
                    }
                    let line = format!(
                        "{} {:13} {display}",
                        if active { "›" } else { " " },
                        FIELDS[i].0
                    );
                    frame.render_widget(
                        if active {
                            line.black().on_light_cyan().bold()
                        } else {
                            line.into()
                        },
                        rect,
                    );
                }
                if editor.is_some() {
                    ("←→ Move  Enter Apply  Esc Back", FIELDS[row].1)
                } else {
                    (
                        "↑↓ Move  Enter Edit  P Preview  Esc Quit",
                        "Blank fields are omitted. Ctrl+U clears a value.",
                    )
                }
            };
            let status = if error.is_empty() {
                info.gray()
            } else {
                error.as_str().yellow()
            };
            frame.render_widget(Paragraph::new(status).wrap(Wrap { trim: true }), note);
            targets.shortcuts(help, hint);
            frame.render_widget(hint.light_cyan().bold(), help);
        })?;
        let key = loop {
            match input(&targets)? {
                Input::Idle => continue,
                Input::Quit => return Ok(None),
                Input::Resize => break None,
                Input::Key(key) => break Some(key),
            }
        };
        let Some(key) = key else { continue };
        if small {
            if key == Esc {
                return Ok(None);
            }
            continue;
        }
        error.clear();
        if !preview.is_empty() {
            match key {
                Up => scroll = scroll.saturating_sub(1),
                Down => scroll += 1,
                Left | Esc => preview.clear(),
                Char('y' | 'Y') => {
                    let file = super::path(&rows[0])?;
                    match super::write(&file, &settings(&rows[1..]), destination) {
                        Ok(()) => return Ok(Some(format!("Saved preset {}", rows[0]))),
                        Err(e) => {
                            error = e.to_string();
                            preview.clear();
                        }
                    }
                }
                _ => {}
            }
        } else if let Some(value) = &mut editor {
            match key {
                Esc => editor = None,
                Enter => rows[row] = editor.take().unwrap(),
                _ => edit_text(value, &mut cursor, key),
            }
        } else {
            match key {
                Esc => return Ok(None),
                Up => row = first.max(row.saturating_sub(1)),
                Down => row = (row + 1).min(rows.len() - 1),
                Clear | Delete => rows[row].clear(),
                Field(_) | Enter | Right => {
                    if let Field(i) = key {
                        row = i;
                    }
                    editor = Some(rows[row].clone());
                    cursor = rows[row].len();
                }
                Char('p' | 'P') => {
                    match super::path(&rows[0]).and_then(|_| json(&settings(&rows[1..]))) {
                        Ok(text) => {
                            preview = format!("Preset {}\n{text}", rows[0]);
                            scroll = 0;
                        }
                        Err(e) => error = e.to_string(),
                    }
                }
                _ => {}
            }
        }
    }
}
