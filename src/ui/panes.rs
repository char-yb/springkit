use super::*;

pub(super) fn project(frame: &mut Frame, area: Rect, app: &App) {
    let block = panel("1  Project".into(), !app.dependencies_focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let start = app.row.saturating_sub(inner.height as usize - 1);
    for (i, field) in app.draft.fields.iter().enumerate().skip(start) {
        let active = i == app.row && !app.dependencies_focused;
        let marker = if app.draft.error(field).is_some() {
            "!"
        } else if active {
            "›"
        } else {
            " "
        };
        let value = if active && app.mode == Mode::Edit {
            let before = tail(&app.input[..app.cursor], inner.width as usize - 16);
            format!("{before}▏{}", &app.input[app.cursor..])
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

pub(super) fn dependencies(frame: &mut Frame, area: Rect, app: &App) {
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
    let search = if app.mode == Mode::Search {
        format!(" / {}▏", tail(&app.query, filter.width as usize - 5))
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
