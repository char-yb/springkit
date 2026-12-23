use super::*;

pub(super) fn review(frame: &mut Frame, area: Rect, app: &App) -> usize {
    let block = panel(
        if app.mode == Mode::Consent {
            "Dependency warnings"
        } else {
            "Review"
        }
        .into(),
        true,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let mut lines = vec![format!(
        "Destination   ./{}",
        app.draft.get(Setting::ArtifactId)
    )];
    for field in &app.draft.fields {
        lines.push(format!(
            "{:12}  {}",
            field.label,
            if field.key == Setting::JavaVersion && field.choices.is_empty() {
                "No Java LTS available".into()
            } else if field.key == Setting::JavaVersion && !field.value.is_empty() {
                format!("{} LTS", field.value)
            } else {
                field.value.clone()
            }
        ));
    }
    lines.push(format!("Dependencies  {}", app.draft.selected.len()));
    for id in &app.draft.selected {
        if let Some((_, item)) = app.draft.catalog.iter().find(|(_, i)| &i.id == id) {
            lines.push(format!("  {} ({id})", item.name));
        }
    }
    if app.mode == Mode::Consent {
        lines = app.warnings.clone();
    }
    let mut wrapped = Vec::new();
    for text in lines {
        let mut current = String::new();
        for c in text.chars() {
            if current.width() + unicode_width::UnicodeWidthChar::width(c).unwrap_or(0)
                > inner.width as usize
            {
                wrapped.push(std::mem::take(&mut current));
            }
            current.push(c);
        }
        wrapped.push(current);
    }
    let start = app
        .scroll
        .min(wrapped.len().saturating_sub(inner.height as usize));
    for (i, text) in wrapped
        .into_iter()
        .skip(start)
        .take(inner.height.into())
        .enumerate()
    {
        line(frame, inner, i as u16, text);
    }
    start
}
