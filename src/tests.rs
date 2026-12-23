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

#[test]
fn java_release_status_distinguishes_unknown_versions() {
    use crate::security::java_status;
    assert_eq!(java_status("21"), "LTS");
    assert_eq!(java_status("27"), "non-LTS");
    assert_eq!(java_status("99"), "LTS unknown");
}
