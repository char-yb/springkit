use crate::domain::Setting;
use crate::initializr::Api;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

fn mock(status: u16, body: impl Into<String>, delay: u64) -> (Api, thread::JoinHandle<String>) {
    let body = body.into();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let api = Api::new(
        format!("http://{}", server.local_addr().unwrap()),
        Duration::from_millis(if delay > 0 { 150 } else { 3000 }),
    )
    .unwrap();
    let handle = thread::spawn(move || {
        let (mut socket, _) = server.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut request = Vec::new();
        let mut buf = [0; 8192];
        loop {
            let n = socket.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            request.extend_from_slice(&buf[..n]);
            if let Some((headers, data)) = std::str::from_utf8(&request)
                .unwrap()
                .split_once("\r\n\r\n")
            {
                let length = headers
                    .lines()
                    .find_map(|l| {
                        l.to_lowercase()
                            .strip_prefix("content-length: ")?
                            .parse::<usize>()
                            .ok()
                    })
                    .unwrap_or(0);
                if data.len() >= length {
                    break;
                }
            }
        }
        thread::sleep(Duration::from_millis(delay));
        let _ = write!(
            socket,
            "HTTP/1.1 {status} Response\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        String::from_utf8(request).unwrap()
    });
    (api, handle)
}

#[test]
fn requests() {
    let (api, req) = mock(200, include_str!("../../tests/fixtures/0.json"), 0);
    let mut draft = api.metadata().unwrap();
    assert!(
        req.join()
            .unwrap()
            .to_lowercase()
            .contains("accept: application/vnd.initializr.v2.3+json")
    );
    let (api, req) = mock(200, r#"{"dependencies":{"web":{}}}"#, 0);
    assert!(api.dependencies("a+b").unwrap().contains("web"));
    assert!(
        req.join()
            .unwrap()
            .starts_with("GET /dependencies?bootVersion=a%2Bb ")
    );
    for (lang, build) in [
        ("java", "maven-project"),
        ("kotlin", "gradle-project-kotlin"),
    ] {
        if lang == "kotlin" {
            draft.set(Setting::Language, lang);
            draft.set(Setting::Build, build);
            draft.set(Setting::Description, "A + B & café");
            draft.set(Setting::PackageName, "dev.custom");
            draft.set(Setting::ArtifactId, "order-api");
            draft.selected = ["web".into(), "data-jpa".into()].into();
        }
        let (api, req) = mock(200, "zip", 0);
        api.generate(&draft.form()).unwrap();
        let request = req.join().unwrap();
        assert!(request.starts_with("POST /starter.zip "));
        let body = request.split_once("\r\n\r\n").unwrap().1;
        let pairs = url::form_urlencoded::parse(body.as_bytes())
            .into_owned()
            .collect::<Vec<_>>();
        assert_eq!(pairs.len(), draft.form().len());
        let form = pairs
            .into_iter()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(form["language"], lang);
        assert_eq!(form["type"], build);
        assert!(!form.contains_key("baseDir"));
        if lang == "kotlin" {
            assert_eq!(form["dependencies"], "data-jpa,web");
            assert_eq!(form["description"], "A + B & café");
            assert_eq!(form["packageName"], "dev.custom");
        } else {
            assert!(!form.contains_key("dependencies"));
        }
    }
}

#[test]
fn network_failures() {
    for (status, body, delay) in [
        (400, r#"{"message":"Bad\u001b[31m field"}"#, 0),
        (200, "broken", 0),
        (200, "{}", 400),
    ] {
        let (api, req) = mock(status, body, delay);
        let e = api.metadata().unwrap_err().to_string();
        if status == 400 {
            assert!(e.contains("Bad") && !e.contains('\x1b'));
        }
        if delay > 0 {
            assert!(e.contains("timed out"));
        }
        req.join().unwrap();
    }
}

#[test]
fn download_limit_includes_32_mib() {
    for size in [32 << 20, (32 << 20) + 1] {
        let (api, req) = mock(200, "x".repeat(size), 0);
        let result = api.generate(&Default::default());
        req.join().unwrap();
        if size == 32 << 20 {
            assert_eq!(result.unwrap().len(), size);
        } else {
            assert!(
                result
                    .unwrap_err()
                    .to_string()
                    .contains("Download too large")
            );
        }
    }
}

#[test]
fn catalog_requires_an_exact_nonempty_version_response() {
    let body = r#"{"bootVersion":"4.2.1","dependencies":{"web":{"groupId":"org.springframework.boot","artifactId":"spring-boot-starter-webmvc","scope":"compile"}}}"#;
    let (api, req) = mock(200, body, 0);
    let catalog = api.catalog("4.2.1").unwrap();
    assert_eq!(
        catalog.dependencies["web"].artifact_id,
        "spring-boot-starter-webmvc"
    );
    assert!(
        req.join()
            .unwrap()
            .starts_with("GET /dependencies?bootVersion=4.2.1 ")
    );
    for (status, response) in [
        (200, body),
        (200, r#"{"bootVersion":"4.0.0","dependencies":{}}"#),
        (200, r#"{"bootVersion":"4.0.0","dependencies":{"web":{}}}"#),
        (400, "unsupported"),
    ] {
        let (api, req) = mock(status, response, 0);
        assert!(api.catalog("4.0.0").is_err());
        req.join().unwrap();
    }
}
