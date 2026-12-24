mod archive;
mod http;
use crate::domain::Draft;
use crate::domain::Setting;
use crate::initializr::parse;

#[test]
fn defaults_follow_server_ids() {
    for (json, expected) in [
        (
            include_str!("../tests/fixtures/0.json"),
            [
                "maven-project",
                "java",
                "A",
                "17",
                "jar",
                "properties",
                "dev.example",
                "demo",
            ],
        ),
        (
            include_str!("../tests/fixtures/1.json"),
            [
                "gradle-project-kotlin",
                "kotlin",
                "B",
                "21",
                "war",
                "yaml",
                "dev.example",
                "orders",
            ],
        ),
    ] {
        let draft = parse(json.as_bytes()).unwrap();
        assert_eq!(
            draft
                .fields
                .iter()
                .take(8)
                .map(|f| f.value.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(draft.fields[0].choices.len(), 2);
    }
}

fn sample() -> Draft {
    parse(include_bytes!("../tests/fixtures/0.json")).unwrap()
}

#[test]
fn unsupported_default_needs_a_choice() {
    let mut m: serde_json::Value =
        serde_json::from_str(include_str!("../tests/fixtures/0.json")).unwrap();
    m["bootVersion"]["default"] = "unknown".into();
    m.as_object_mut().unwrap().remove("configurationFileFormat");
    let draft = parse(&serde_json::to_vec(&m).unwrap()).unwrap();
    assert!(draft.get(Setting::BootVersion).is_empty());
    assert!(draft.problem().is_some());
    assert!(!draft.form().contains_key("configurationFileFormat"));
}

#[test]
fn overrides_and_validation() {
    let mut draft = sample();
    draft.set(Setting::ArtifactId, "Order_API-2");
    assert_eq!(draft.get(Setting::PackageName), "dev.example.orderapi2");
    draft.set(Setting::PackageName, "dev.custom");
    draft.set(Setting::Name, "Custom");
    draft.set(Setting::ArtifactId, "demo");
    assert_eq!(draft.get(Setting::PackageName), "dev.custom");
    assert_eq!(draft.get(Setting::Name), "Custom");
    draft.reset(Setting::PackageName);
    assert_eq!(draft.get(Setting::PackageName), "dev.example.demo");
    for invalid in ["../demo", ".", "demo.", "-bad", "x/y", "中文", ""] {
        draft.set(Setting::ArtifactId, invalid);
        assert!(draft.problem().is_some());
    }
    draft.set(Setting::ArtifactId, "demo");
    for invalid in ["a.class", "a..b", "a.9bad", "no-hyphen", ""] {
        draft.set(Setting::PackageName, invalid);
        assert!(draft.problem().is_some());
    }
}

use crate::app::Key::*;
use crate::app::{App, Effect, Mode};

#[test]
fn keyboard_flow() {
    let mut a = App::new(sample());
    a.compatible(1, ["web".into(), "data-jpa".into()].into());
    a.row = 7;
    a.key(Enter);
    a.key(Char('X'));
    a.key(Esc);
    assert_eq!(a.draft.get(Setting::ArtifactId), "demo");
    a.key(Tab);
    for query in ["web", "DATA JPA"] {
        a.key(Char('/'));
        for c in query.chars() {
            assert_eq!(a.key(Char(c)), Effect::None);
        }
        a.key(Enter);
        a.key(Char(' '));
    }
    assert_eq!(a.draft.form()["dependencies"], "data-jpa,web");
    a.key(Enter);
    assert_eq!(a.mode, Mode::Review);
    assert_eq!(a.key(Enter), Effect::Generate);
    assert_eq!(a.key(Enter), Effect::None);
    assert_eq!(a.key(Esc), Effect::Cancel);
    assert_eq!(a.draft.selected.len(), 2);
    a.key(Esc);
    a.key(Esc);
    a.key(Esc);
    assert_eq!(a.mode, Mode::Discard);
}

#[test]
fn stale_compatibility_cannot_unblock() {
    let mut a = App::new(sample());
    a.draft.selected.insert("web".into());
    a.row = 2;
    assert_eq!(a.key(Right), Effect::Fetch);
    assert!(a.blocker().is_some());
    a.compatible(2, Default::default());
    assert!(a.blocker().unwrap().contains("web"));
    a.key(Right);
    a.compatible(1, ["web".into()].into());
    assert!(a.blocker().is_some());
    a.compatible(3, ["web".into()].into());
    a.compatible(2, Default::default());
    assert!(a.blocker().is_none());
}

#[test]
fn header_keeps_destination_and_count_when_resized() {
    let mut app = App::new(sample());
    app.parent = "long-folder/".repeat(10);
    app.draft.selected.insert("web".into());
    for (w, h, logo) in [(96, 22, "⣠⣶⣿"), (40, 16, "⣰⠾⠛"), (40, 12, "SpringKit")] {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
        terminal
            .draw(|frame| {
                crate::ui::draw(frame, &app);
            })
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        for expected in [logo, "SpringKit", "demo", "1 selected", "Project"] {
            assert!(text.contains(expected), "{expected} missing at {w}x{h}");
        }
    }
}

#[test]
fn layout_keeps_focus_on_resize() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut a = App::new(sample());
    a.row = 11;
    for (w, h, expected) in [
        (100, 26, "Dependencies"),
        (42, 12, "Package"),
        (25, 8, "Resize"),
    ] {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| {
            crate::ui::draw(f, &a);
        })
        .unwrap();
        let text: String = t
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn incompatible_selection_is_easy_to_remove_after_a_filtered_search() {
    let mut app = App::new(sample());
    app.draft.selected.insert("web".into());
    app.query = "jpa".into();
    app.row = 2;
    app.key(Right);
    app.compatible(2, ["data-jpa".into()].into());
    app.key(Tab);
    assert_eq!(app.results()[app.hit], 0);
    assert!(screen_text(&app).contains("[!] Spring Web"));
    app.key(Char(' '));
    assert!(app.draft.selected.is_empty());
    assert!(app.blocker().is_none());
}

#[test]
fn edits_handle_unicode_and_cancelled_choices() {
    let mut app = App::new(sample());
    app.key(Enter);
    app.key(Down);
    app.key(Esc);
    assert_eq!(app.draft.get(Setting::Build), "maven-project");
    app.row = 9;
    app.key(Enter);
    for key in [
        Char('한'),
        Char('文'),
        Left,
        Backspace,
        Char('A'),
        End,
        Char('é'),
        Enter,
    ] {
        app.key(key);
    }
    assert_eq!(app.draft.get(Setting::Description), "A文é");
}

#[test]
fn advisories_require_explicit_consent() {
    let mut app = App::new(sample());
    app.mode = Mode::Generating;
    app.finish_check(vec!["example:library 1.0 - CVE-2099-1234".into()]);
    assert_eq!(app.key(Enter), Effect::None);
    assert_eq!(app.key(Char('n')), Effect::Cancel);
    assert_eq!(app.mode, Mode::Review);
    app.mode = Mode::Generating;
    app.finish_check(vec!["Incomplete check".into()]);
    assert_eq!(app.key(Char('y')), Effect::Publish);
    assert_ne!(app.key(Char('y')), Effect::Publish);
}

#[test]
fn java_release_status_distinguishes_unknown_versions() {
    use crate::security::java_status;
    assert_eq!(java_status("21"), "LTS");
    assert_eq!(java_status("27"), "non-LTS");
    assert_eq!(java_status("99"), "LTS unknown");
}

#[test]
fn only_offered_lts_java_versions_are_selectable() {
    let mut draft = sample();
    let java = draft
        .fields
        .iter_mut()
        .find(|f| f.key == Setting::JavaVersion)
        .unwrap();
    java.value = "27".into();
    java.choices[0].id = "27".into();
    let app = App::new(draft);
    let java = app
        .draft
        .fields
        .iter()
        .find(|f| f.key == Setting::JavaVersion)
        .unwrap();
    assert_eq!(java.choices.len(), 1);
    assert_eq!(java.value, java.choices[0].id);
    assert_ne!(java.value, "27");
}

fn screen_text(app: &App) -> String {
    let mut t = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 18)).unwrap();
    t.draw(|frame| {
        crate::ui::draw(frame, app);
    })
    .unwrap();
    t.backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect()
}

#[test]
fn dependency_marker_tracks_selection_while_focused() {
    let mut app = App::new(sample());
    app.compatible(1, ["data-jpa".into()].into());
    app.query = "jpa".into();
    app.key(Tab);
    assert!(screen_text(&app).contains("[ ] Spring Data JPA"));
    app.key(Char(' '));
    assert!(screen_text(&app).contains("[v] Spring Data JPA"));
    app.key(Char(' '));
    assert!(screen_text(&app).contains("[ ] Spring Data JPA"));
}

#[test]
fn missing_java_never_claims_lts() {
    let mut draft = sample();
    let java = draft
        .fields
        .iter_mut()
        .find(|f| f.key == Setting::JavaVersion)
        .unwrap();
    java.value = "27".into();
    java.choices.clear();
    let mut app = App::new(draft);
    app.mode = Mode::Review;
    assert_eq!(app.key(Enter), Effect::None);
    assert!(screen_text(&app).contains("No Java LTS available"));
}

#[test]
fn consent_is_visible_and_bound_to_one_scan() {
    let mut app = App::new(sample());
    app.compatible(1, Default::default());
    app.mode = Mode::Review;
    for warning in ["CVE-2025-48924", "New result"] {
        assert_eq!(app.key(Enter), Effect::Generate);
        app.finish_check(vec![warning.into()]);
        let display = screen_text(&app);
        assert!(
            display.contains(warning)
                && display.contains("Default: No")
                && display.contains("Y Save anyway")
        );
        assert_eq!(app.key(Enter), Effect::None);
        assert_eq!(app.key(Esc), Effect::Cancel);
        assert!(app.warnings.is_empty());
    }
}

#[test]
fn single_dependency_uses_singular_count() {
    let mut app = App::new(sample());
    app.compatible(1, ["web".into()].into());
    app.key(Char('/'));
    app.key(Char('w'));
    app.key(Enter);
    assert!(screen_text(&app).contains("(1 result)"));
}

#[test]
fn folder_editor_keeps_the_request_local() {
    let mut app = App::new(sample());
    app.mode = Mode::Review;
    let form = app.draft.form();
    app.key(Char('p'));
    assert!(screen_text(&app).contains("Parent folder"));
    app.key(Clear);
    for c in "내 프로젝트".chars() {
        app.key(Char(c));
    }
    assert_eq!(app.input, "내 프로젝트");
    assert!(
        screen_text(&app)
            .replace(' ', "")
            .contains("내프로젝트/demo")
    );
    app.key(Esc);
    assert_eq!(app.mode, Mode::Review);
    assert!(screen_text(&app).contains("./demo"));
    assert_eq!(app.draft.form(), form);
}
