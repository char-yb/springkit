//! Drive terminal input and asynchronous requests. Only this thread publishes.
use crate::app::Key::{Char, Enter, Esc};
use crate::security::Catalog;
use crate::{
    app::{App, Effect, Mode},
    initializr::Api,
    project,
    terminal::{Input, Session, input},
    ui,
};
use anyhow::Result;
use std::{path::PathBuf, time::Duration};

mod folder;
pub(crate) mod source;
pub(crate) mod tasks;
use tasks::{Tasks, completed, spawn};

pub fn run(options: &crate::init::Options) -> Result<Option<PathBuf>> {
    let (_session, mut screen) = Session::enter()?;
    let Some((api, mut draft, catalog)) = load(&mut screen)? else {
        return Ok(None);
    };
    options.configure(&mut draft)?;
    let mut app = App::new(draft);
    app.parent = options.parent.clone();
    let mut services = options.settings.docker.clone();
    let mut tasks = Tasks::new(catalog);
    tasks.fetch(&app, &api);
    let mut targets = ui::Targets::default();
    let mut redraw = true;
    loop {
        if redraw {
            screen.draw(|frame| app.scroll = ui::draw(frame, &app, &mut targets))?;
            redraw = false;
        }
        match input(&targets)? {
            Input::Quit => return Ok(None),
            Input::Resize => redraw = true,
            Input::Key(code)
                if !ui::small((ratatui::layout::Position::ORIGIN, screen.size()?).into()) =>
            {
                redraw = true;
                let effect = app.key(code);
                if app.mode == Mode::Review {
                    app.destination_error = project::check_destination(&app.destination())
                        .err()
                        .map(|e| e.to_string());
                }
                match effect {
                    Effect::Open(kind) => match source::pick(&mut screen, kind, &app.draft)? {
                        source::Outcome::Quit => return Ok(None),
                        source::Outcome::Cancel => {}
                        source::Outcome::Apply(draft, docker) => {
                            app.apply_source(draft);
                            services = docker;
                            tasks.fetch(&app, &api);
                        }
                    },
                    Effect::SavePreset => {
                        app.preset_notice =
                            crate::preset::capture(&mut screen, &app.draft, services.clone())?;
                    }
                    Effect::PickFolder => {
                        match folder::pick() {
                            Ok(Some(path)) => app.set_folder_input(path),
                            Ok(None) => {}
                            Err(e) => app.folder_error = Some(e.to_string()),
                        }
                        screen.clear()?;
                    }
                    Effect::ApplyFolder => {
                        folder::apply(&mut app);
                        if code == crate::app::Key::Review && app.mode == Mode::Browse {
                            app.mode = Mode::Review;
                        }
                    }
                    Effect::Quit => return Ok(None),
                    Effect::Fetch => tasks.fetch(&app, &api),
                    Effect::Publish => match tasks.publish(&app) {
                        Ok(dest) => return Ok(Some(dest)),
                        Err(e) => {
                            app.scroll = 0;
                            app.failure = format!("{e:#}");
                            app.mode = Mode::Failed;
                        }
                    },
                    Effect::Generate => tasks.generate(&app, &api),
                    Effect::Cancel => tasks.cancel(),
                    Effect::None => {}
                }
            }
            _ => {}
        }
        if tasks.update_dependencies(&mut app) {
            redraw = true;
        }
        if let Some(result) = tasks.update_project(&mut app) {
            match result {
                Ok(()) => redraw = true,
                Err(e) => {
                    app.scroll = 0;
                    app.failure = format!("{e:#}");
                    app.mode = Mode::Failed;
                    redraw = true;
                }
            }
        }
    }
}

fn load(
    screen: &mut crate::terminal::Screen,
) -> Result<Option<(Api, crate::domain::Draft, Catalog)>> {
    let mut targets = ui::Targets::default();
    'retry: loop {
        let loading = |f: &mut ratatui::Frame, targets: &mut ui::Targets| {
            *targets = ui::Targets::default();
            let title = "SpringKit   Esc Quit";
            targets.labels(
                f.area().inner(ratatui::layout::Margin::new(2, 0)),
                title,
                &[("Esc Quit", Esc)],
            );
            ui::message(f, title, "Loading Spring Initializr...");
        };
        screen.draw(|f| loading(f, &mut targets))?;
        let metadata = spawn(|| {
            let api = Api::new("https://start.spring.io".into(), Duration::from_secs(30))?;
            let lifecycle = std::thread::spawn(Catalog::load);
            let mut draft = api.metadata()?;
            let catalog = lifecycle
                .join()
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default();
            catalog.prefer_boot_lts(&mut draft);
            Ok((api, draft, catalog))
        });
        loop {
            if let Some(result) = completed(&metadata) {
                match result {
                    Ok(pair) => return Ok(Some(pair)),
                    Err(e) => loop {
                        screen.draw(|f| {
                            targets = ui::Targets::default();
                            let title = "SpringKit · R Retry   Esc Quit";
                            targets.labels(
                                f.area().inner(ratatui::layout::Margin::new(2, 0)),
                                title,
                                &[("R Retry", Char('r')), ("Esc Quit", Esc)],
                            );
                            ui::message(f, title, &format!("{e:#}"))
                        })?;
                        match input(&targets)? {
                            Input::Quit | Input::Key(Esc | Char('q')) => return Ok(None),
                            Input::Key(Char('r' | 'R') | Enter) => continue 'retry,
                            _ => {}
                        }
                    },
                }
            }
            match input(&targets)? {
                Input::Quit | Input::Key(Esc) => return Ok(None),
                Input::Resize => {
                    screen.draw(|f| loading(f, &mut targets))?;
                }
                _ => {}
            }
        }
    }
}
