use super::*;

pub(super) fn project(frame: &mut Frame, area: Rect, app: &App, targets: &mut Targets) {
    let focused = !app.dependencies_focused && !matches!(app.mode, Mode::Sources(_));
    let block = panel("1  Project".into(), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if app.mode != Mode::Edit {
        targets.pane(area, false);
        if app.dependencies_focused {
            targets.add(area.rows().next().unwrap(), Key::Tab);
        }
    }
    let start = app.row.saturating_sub(inner.height as usize - 1);
    for (i, field) in app
        .draft
        .fields
        .iter()
        .enumerate()
        .skip(start)
        .take(inner.height as usize)
    {
        let row = Rect::new(inner.x, inner.y + (i - start) as u16, inner.width, 1);
        if app.mode != Mode::Edit {
            targets.add(row, Key::Field(i));
        }
        let active = i == app.row && focused;
        let marker = if app.draft.error(field).is_some() {
            "!"
        } else if active {
            "›"
        } else {
            " "
        };
        let value = if active && app.mode == Mode::Edit {
            targets.editor(
                Rect::new(row.x + 14, row.y, row.width - 14, 1),
                &app.input,
                app.cursor,
            )
        } else if field.key == Setting::JavaVersion && !field.value.is_empty() {
            format!("‹ {} LTS ›", field.value)
        } else if field.choices.is_empty() {
            field.value.clone()
        } else {
            format!(
                "‹ {} ›",
                field
                    .choices
                    .iter()
                    .find(|o| o.id == field.value)
                    .map_or("Choose...", |o| o.name.as_str())
            )
        };
        line(
            frame,
            inner,
            (i - start) as u16,
            format!("{marker} {:11} {value}", field.label).set_style(focus(active)),
        );
    }
}

pub(super) fn dependencies(frame: &mut Frame, area: Rect, app: &App, targets: &mut Targets) {
    let rows = app.results();
    let block = panel(
        format!("2  Dependencies · {}", app.draft.selected.len()),
        app.dependencies_focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [filter, list, detail] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(3),
    ])
    .areas(inner);
    if app.mode != Mode::Edit {
        targets.pane(area, true);
        if !app.dependencies_focused {
            targets.add(area.rows().next().unwrap(), Key::Tab);
        }
        if matches!(app.mode, Mode::Browse | Mode::Sources(_)) {
            targets.add(filter, Key::Char('/'));
        }
    }
    let search = if app.mode == Mode::Search {
        format!(
            " / {}",
            targets.editor(
                Rect::new(filter.x + 3, filter.y, filter.width - 3, 1),
                &app.query,
                app.cursor
            )
        )
    } else if app.query.is_empty() {
        " / Search by name, ID or category".into()
    } else {
        let label = if rows.len() == 1 { "result" } else { "results" };
        format!(" / {}   ({} {label})", app.query, rows.len())
    };
    line(
        frame,
        filter,
        0,
        search.set_style(focus(app.mode == Mode::Search)),
    );
    if rows.is_empty() {
        if matches!(app.mode, Mode::Browse | Mode::Sources(_)) {
            let first = list.rows().next().unwrap();
            if app.fetch_error.is_some() {
                targets.add(first, Key::Char('r'));
            } else if app.allowed.is_some() {
                targets.add(first, Key::Char('/'));
            }
        }
        line(
            frame,
            list,
            0,
            if app.allowed.is_some() {
                " No results · / New search"
            } else if app.fetch_error.is_some() {
                " R Retry"
            } else {
                " Waiting for compatible dependencies..."
            },
        );
        return;
    }
    let start = app.hit.saturating_sub(list.height as usize - 1);
    for (i, &index) in rows.iter().enumerate().skip(start).take(list.height.into()) {
        if app.mode != Mode::Edit {
            targets.add(
                Rect::new(list.x, list.y + (i - start) as u16, list.width, 1),
                Key::Dependency(i),
            );
        }
        let item = &app.draft.catalog[index].1;
        let checked = app.draft.selected.contains(&item.id);
        let mark = if app.incompatible(&item.id) {
            "!"
        } else if checked {
            "v"
        } else {
            " "
        };
        let mut style = if checked {
            Style::new().fg(GREEN)
        } else {
            Style::default()
        };
        if i == app.hit && app.dependencies_focused && app.mode != Mode::Search {
            style = focus(true);
        }
        line(
            frame,
            list,
            (i - start) as u16,
            format!(" [{mark}] {}", item.name).set_style(style),
        );
    }
    let (cat, item) = &app.draft.catalog[rows[app.hit]];
    line(
        frame,
        detail,
        0,
        format!(" {cat}  ·  {}", item.id).fg(ACCENT),
    );
    let desc = Rect::new(
        detail.x + 1,
        detail.y + 1,
        detail.width - 1,
        detail.height - 1,
    );
    frame.render_widget(
        Paragraph::new(item.description.as_str()).wrap(Wrap { trim: true }),
        desc,
    );
}
