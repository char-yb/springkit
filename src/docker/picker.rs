use super::{FILE, SERVICES, compose, parse_port, save};
use crate::{
    app::Key,
    terminal::{Input, Session, input},
    ui,
};
use anyhow::Result;
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph, Wrap},
};

pub(super) fn run(existing: Option<&str>) -> Result<bool> {
    let (_session, mut screen) = Session::enter()?;
    let mut selected = [None; SERVICES.len()];
    let mut ports = SERVICES.map(|service| service.port);
    let mut row = 0;
    let mut editing: Option<String> = None;
    let mut preview = String::new();
    let mut error = String::new();
    let mut scroll = 0;
    loop {
        let mut max_scroll = 0;
        screen.draw(|frame| {
            if ui::small(frame.area()) {
                ui::message(frame, "Resize", "Resize to 40 × 12 or larger. Esc cancel");
                return;
            }
            let [header, body, footer] = Layout::vertical([
                Constraint::Length(1),
                Constraint::Min(8),
                Constraint::Length(3),
            ])
            .areas(frame.area());
            frame.render_widget(
                Line::from(vec![
                    " SpringKit ".black().on_light_green().bold(),
                    "  Local Docker services".bold(),
                ]),
                header,
            );
            let block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().light_cyan())
                .title(format!(" {FILE} "));
            let inner = block.inner(body);
            frame.render_widget(block, body);
            let hints = if !preview.is_empty() {
                max_scroll = preview.lines().count().saturating_sub(1);
                scroll = scroll.min(max_scroll);
                let lines: Vec<_> = preview.lines().skip(scroll).map(Line::from).collect();
                frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
                ["↑↓ Scroll   Y Save   Esc Back", ""]
            } else {
                let mut lines = vec!["     Service          Host port".gray().into()];
                for (i, service) in SERVICES.iter().enumerate() {
                    let mark = if selected[i].is_some() { "v" } else { " " };
                    let port = if i == row
                        && let Some(value) = &editing
                    {
                        format!("{value}▏")
                    } else {
                        ports[i].to_string()
                    };
                    let line = format!(" [{mark}] {:16} {port}", service.image);
                    lines.push(
                        if i == row {
                            line.black().on_light_cyan().bold()
                        } else if selected[i].is_some() {
                            line.light_green()
                        } else {
                            line.into()
                        }
                        .into(),
                    );
                }
                lines.push(match existing {
                    Some(file) => format!(" {file} kept separate").yellow().into(),
                    None => " Local only · 127.0.0.1".gray().into(),
                });
                frame.render_widget(Paragraph::new(lines), inner);
                if editing.is_some() {
                    ["Type port   Enter Select   Esc Back", ""]
                } else {
                    [
                        "↑↓ Move   Space Pick   P Port",
                        "Enter Preview   Esc Cancel",
                    ]
                }
            };
            frame.render_widget(
                Paragraph::new(vec![
                    Line::from(hints[0]).light_cyan(),
                    Line::from(hints[1]).light_cyan(),
                    Line::from(error.as_str()).yellow(),
                ]),
                footer,
            );
        })?;
        let key = loop {
            match input()? {
                Input::Quit => return Ok(false),
                Input::Idle => continue,
                Input::Resize => break None,
                Input::Key(k) => break Some(k),
            }
        };
        let Some(key) = key else { continue };
        let size = screen.size()?;
        if ui::small(Rect::new(0, 0, size.width, size.height)) {
            if key == Key::Esc {
                return Ok(false);
            }
            continue;
        }
        error.clear();
        if !preview.is_empty() {
            match key {
                Key::Esc => preview.clear(),
                Key::Up => scroll = scroll.saturating_sub(1),
                Key::Down => scroll = (scroll + 1).min(max_scroll),
                Key::Char('y' | 'Y') => match save(&selected, &preview) {
                    Ok(()) => return Ok(true),
                    Err(e) => {
                        error = e.to_string();
                        preview.clear();
                    }
                },
                _ => (),
            }
        } else if let Some(value) = &mut editing {
            match key {
                Key::Char(c) if c.is_ascii_digit() && value.len() < 5 => value.push(c),
                Key::Backspace => {
                    value.pop();
                }
                Key::Clear => value.clear(),
                Key::Esc => editing = None,
                Key::Enter => match parse_port(value) {
                    Ok(port) => {
                        ports[row] = port;
                        selected[row] = Some(port);
                        editing = None;
                    }
                    Err(e) => error = e.to_string(),
                },
                _ => (),
            }
        } else {
            match key {
                Key::Esc => return Ok(false),
                Key::Up => row = row.saturating_sub(1),
                Key::Down => row = (row + 1).min(SERVICES.len() - 1),
                Key::Char(' ') => selected[row] = selected[row].is_none().then_some(ports[row]),
                Key::Char('p' | 'P') => editing = Some(String::new()),
                Key::Enter => match compose(&selected) {
                    Ok(yaml) => {
                        preview = yaml;
                        scroll = 0;
                    }
                    Err(e) => error = e.to_string(),
                },
                _ => (),
            }
        }
    }
}
