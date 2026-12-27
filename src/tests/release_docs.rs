//! Reproducible, offline walkthroughs rendered by the same view as springkit init.
use super::*;
use ratatui::{
    Terminal,
    backend::TestBackend,
    style::{Color, Modifier},
};
use std::{fmt::Write, fs};

#[test]
#[ignore = "run make check-release-docs from a repository checkout"]
fn walkthrough() {
    let version = concat!("v", env!("CARGO_PKG_VERSION"));
    if let Ok(tag) = std::env::var("SPRINGKIT_RELEASE_TAG") {
        assert_eq!(tag, version);
    }
    let write = std::env::var("SPRINGKIT_WRITE_DOCS").as_deref() == Ok("1");
    let readme = fs::read_to_string("README.md").unwrap();
    let (before, rest) = readme.split_once("In this [v").unwrap();
    let (_, after) = rest
        .split_once(" Kotlin walkthrough](docs/init.md)")
        .unwrap();
    let expected = format!("{before}In this [{version} Kotlin walkthrough](docs/init.md){after}");
    if write {
        fs::write("README.md", &expected).unwrap();
    } else {
        assert!(
            readme == expected,
            "README walkthrough must show {version}. Run make release-docs"
        );
    }
    assert!(readme.contains("](docs/screenshots/dependencies.svg)"));
    let guide = fs::read_to_string("docs/init.md").unwrap();
    let capture = |name: &str, app: &App| {
        let path = format!("screenshots/{name}.svg");
        assert!(guide.contains(&format!("]({path})")));
        let file = format!("docs/{path}");
        let svg = render(app);
        assert!(svg.contains(version));
        if write {
            fs::write(&file, svg).unwrap();
        } else {
            assert!(
                fs::read_to_string(&file).unwrap() == svg,
                "{file} is stale. Run make release-docs"
            );
        }
    };
    let mut draft = sample();
    draft.fields[0]
        .choices
        .iter_mut()
        .find(|choice| choice.id == "gradle-project-kotlin")
        .unwrap()
        .name = "Gradle - Kotlin".into();
    draft.fields[2].choices[0].id = "4.2.1".into();
    draft.fields[2].choices[0].name = "4.2.1".into();
    draft.catalog[1].1.description =
        "Persist data in SQL stores with Java Persistence API using Spring Data and Hibernate."
            .into();
    for (field, value) in [
        (Setting::Build, "gradle-project-kotlin"),
        (Setting::Language, "kotlin"),
        (Setting::BootVersion, "4.2.1"),
        (Setting::ArtifactId, "order-api"),
        (Setting::Version, "0.0.1-SNAPSHOT"),
    ] {
        draft.set(field, value);
    }
    let mut app = App::new(draft);
    app.compatible(1, ["web".into(), "data-jpa".into()].into());
    capture("project", &app);
    app.key(Tab);
    for query in ["spring web", "spring data jpa"] {
        app.key(Char('/'));
        for c in query.chars() {
            app.key(Char(c));
        }
        app.key(Enter);
        app.key(Char(' '));
    }
    assert_eq!(app.draft.form()["dependencies"], "data-jpa,web");
    capture("dependencies", &app);
    app.key(Enter);
    assert_eq!(app.mode, Mode::Review);
    capture("review", &app);
    app.finish_check(vec![
        "Example advisory: org.apache.commons:commons-lang3".into(),
        "Some transitive dependencies could not be checked.".into(),
    ]);
    capture("consent", &app);
}

fn color(value: Color) -> &'static str {
    match value {
        Color::Black => "#101418",
        Color::LightGreen => "#85ed80",
        Color::LightCyan => "#7be5f5",
        Color::Gray => "#c7d2db",
        Color::DarkGray => "#607384",
        Color::LightYellow => "#ffd873",
        _ => "#edf5fa",
    }
}

fn render(app: &App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(96, 26)).unwrap();
    terminal
        .draw(|frame| {
            crate::ui::draw(frame, app, &mut Default::default());
        })
        .unwrap();
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="560" viewBox="0 0 1000 560">
<rect width="1000" height="560" fill="#101418"/>
<g font-family="Menlo,Consolas,DejaVu Sans Mono,monospace" font-size="16" xml:space="preserve">
"##,
    );
    for (y, row) in terminal.backend().buffer().content.chunks(96).enumerate() {
        let mut start = 0;
        for cells in row.chunk_by(|a, b| a.style() == b.style()) {
            let x = 20 + start * 10;
            let top = 20 + y * 20;
            let width = cells.len() * 10;
            start += cells.len();
            let cell = &cells[0];
            if cell.bg != Color::Reset {
                writeln!(
                    svg,
                    r#"<rect x="{x}" y="{top}" width="{width}" height="20" fill="{}"/>"#,
                    color(cell.bg)
                )
                .unwrap();
            }
            let text: String = cells.iter().map(|c| c.symbol()).collect();
            if text.trim().is_empty() {
                continue;
            }
            let escaped = text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace(' ', "&#160;");
            let bold = if cell.modifier.contains(Modifier::BOLD) {
                r#" font-weight="bold""#
            } else {
                ""
            };
            writeln!(svg, r#"<text x="{x}" y="{}" fill="{}" textLength="{width}" lengthAdjust="spacingAndGlyphs"{bold}>{escaped}</text>"#, top + 15, color(cell.fg)).unwrap();
        }
    }
    svg.push_str("</g>\n</svg>\n");
    svg
}
