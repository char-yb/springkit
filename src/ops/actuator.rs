use super::Endpoint;
use crate::{
    app::Key,
    terminal::{Input, Session, input},
};
use anyhow::{Context, Result, ensure};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Paragraph, Wrap},
};
use reqwest::{blocking::Client, redirect::Policy};
use serde_json::Value;
use std::{
    io::Read,
    thread,
    time::{Duration, Instant},
};

pub(super) fn client() -> Result<Client> {
    Ok(Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(2))
        .build()?)
}

fn get(client: &Client, endpoint: &Endpoint, suffix: &str) -> Result<Value> {
    let url = format!(
        "http://127.0.0.1:{}{}/{}",
        endpoint.port, endpoint.path, suffix
    );
    let mut response = client.get(url).send()?;
    if !(suffix == "health" && response.status().as_u16() == 503) {
        response = response.error_for_status()?;
        ensure!(response.status().is_success(), "Actuator redirect refused");
    }
    let mut bytes = Vec::new();
    response.take(1_048_577).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 1_048_576, "Actuator response too large");
    Ok(serde_json::from_slice(&bytes)?)
}

pub(super) fn health(client: &Client, endpoint: &Endpoint) -> Result<Value> {
    let health = get(client, endpoint, "health")?;
    ensure!(
        health["status"].is_string(),
        "Missing Actuator health status"
    );
    Ok(health)
}

fn measurement(data: &Value, key: &str) -> Option<f64> {
    data["measurements"]
        .as_array()?
        .iter()
        .find(|m| m["statistic"] == key)?["value"]
        .as_f64()
}

fn label(value: &Value) -> String {
    value
        .as_str()
        .unwrap_or("—")
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect()
}

fn report(
    client: &Client,
    endpoint: &Endpoint,
    previous: &mut Option<(Instant, f64)>,
) -> Result<String> {
    let health = health(client, endpoint)
        .context("Cannot read Actuator health. Check the port, path and access settings")?;
    let optional = |suffix: &str| get(client, endpoint, suffix).unwrap_or_default();
    let info = optional("info");
    let metric = |name: &str| measurement(&optional(&format!("metrics/{name}")), "VALUE");
    let format_metric = |value: Option<f64>, scale: f64, unit: &str| {
        value
            .map(|v| format!("{:.1}{unit}", v * scale))
            .unwrap_or_else(|| "—".into())
    };
    let uptime = format_metric(metric("process.uptime"), 1.0, " s");
    let cpu = format_metric(
        metric("process.cpu.usage").filter(|v| *v >= 0.0),
        100.0,
        "%",
    );
    let memory = format_metric(metric("jvm.memory.used"), 1.0 / 1048576.0, " MiB");
    let requests = optional("metrics/http.server.requests");
    let count = measurement(&requests, "COUNT");
    let avg = count
        .filter(|n| *n > 0.0)
        .and_then(|n| Some(measurement(&requests, "TOTAL_TIME")? / n));
    let now = Instant::now();
    let rate = count.and_then(|n| {
        previous
            .filter(|(_, last)| n >= *last)
            .map(|(start, last)| (n - last) / now.duration_since(start).as_secs_f64())
    });
    *previous = count.map(|n| (now, n));
    let mut result = format!(
        "Health         {}\nApplication    {}\nVersion        {}\nUptime         {uptime}\nProcess CPU    {cpu}\nJVM memory     {memory}\nHTTP requests  {}\nMean latency   {}",
        label(&health["status"]),
        label(&info["build"]["name"]),
        label(&info["build"]["version"]),
        count.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
        format_metric(avg, 1000.0, " ms")
    );
    if let Some(rate) = rate {
        result.push_str(&format!("\nThroughput     {rate:.2} req/s"));
    }
    if let Some(components) = health["components"].as_object() {
        for (name, component) in components {
            let safe: String = name.chars().filter(|c| !c.is_control()).take(25).collect();
            result.push_str(&format!("\n{safe:14} {}", label(&component["status"])));
        }
    }
    Ok(result)
}

pub(super) fn show(mut endpoint: Endpoint, watch: bool) -> Result<()> {
    endpoint.path = endpoint.path.trim_end_matches('/').into();
    ensure!(
        (endpoint.path.is_empty() || endpoint.path.starts_with('/'))
            && endpoint
                .path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/_-".contains(&b)),
        "Use a local path such as /actuator"
    );
    let client = client()?;
    if !watch {
        println!("{}", report(&client, &endpoint, &mut None)?);
        return Ok(());
    }
    let (_guard, mut screen) = Session::enter()?;
    let title = format!(" SpringKit · 127.0.0.1:{}{} ", endpoint.port, endpoint.path);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut previous = None;
        loop {
            let sample =
                report(&client, &endpoint, &mut previous).unwrap_or_else(|e| format!("{e:#}"));
            if tx.send(sample).is_err() {
                break;
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
    let mut text = String::from("Connecting…");
    let mut scroll = 0;
    let mut targets = crate::ui::Targets::default();
    let mut redraw = true;
    loop {
        if let Ok(sample) = rx.try_recv() {
            text = sample;
            redraw = true;
        }
        if redraw {
            screen.draw(|f| {
                targets = crate::ui::Targets::default();
                targets.wheel(f.area(), Key::Up, Key::Down);
                let help = " ↑↓ Scroll   q / Esc Quit ";
                if let Some(bottom) = f.area().rows().next_back() {
                    targets.labels(
                        bottom.inner(Margin::new(1, 0)),
                        help,
                        &[("↑", Key::Up), ("↓", Key::Down), ("q / Esc Quit", Key::Esc)],
                    );
                }
                let block = Block::bordered()
                    .border_type(BorderType::Rounded)
                    .title(title.as_str().light_green().bold())
                    .title_bottom(help.light_cyan());
                let lines: Vec<_> = text
                    .lines()
                    .map(|row| {
                        let Some((name, value)) = row.split_once("  ") else {
                            return Line::from(row);
                        };
                        let value = match value.trim() {
                            "UP" => value.light_green().bold(),
                            "DOWN" | "OUT_OF_SERVICE" => value.light_red().bold(),
                            "—" => value.gray(),
                            _ => value.into(),
                        };
                        Line::from(vec![name.light_cyan(), "  ".into(), value])
                    })
                    .collect();
                let content = Paragraph::new(lines)
                    .block(block)
                    .wrap(Wrap { trim: false });
                scroll = scroll.min(
                    content
                        .line_count(f.area().width)
                        .saturating_sub(f.area().height as usize) as u16,
                );
                f.render_widget(content.scroll((scroll, 0)), f.area());
            })?;
            redraw = false;
        }
        match input(&targets)? {
            Input::Quit | Input::Key(Key::Esc | Key::Char('q' | 'Q')) => return Ok(()),
            Input::Resize => redraw = true,
            Input::Key(Key::Down | Key::Right) => {
                scroll = scroll.saturating_add(1);
                redraw = true;
            }
            Input::Key(Key::Up | Key::Left) => {
                scroll = scroll.saturating_sub(1);
                redraw = true;
            }
            _ => (),
        }
    }
}
