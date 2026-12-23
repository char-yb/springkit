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
mod tasks;
use tasks::{Tasks, completed, spawn};

pub fn run() -> Result<Option<PathBuf>> {
    let (_session, mut screen) = Session::enter()?;
    let Some((api, draft, catalog)) = load(&mut screen)? else {
        return Ok(None);
    };
    let mut app = App::new(draft);
    let mut tasks = Tasks::new(catalog);
    tasks.fetch(&app, &api);
    let mut redraw = true;
    loop {
        if redraw {
            screen.draw(|frame| app.scroll = ui::draw(frame, &app))?;
            redraw = false;
        }
        match input()? {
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
                    Effect::PickFolder => {
                        match folder::pick() {
                            Ok(Some(path)) => app.set_folder_input(path),
                            Ok(None) => {}
                            Err(e) => app.folder_error = Some(e.to_string()),
                        }
                        screen.clear()?;
                    }
                    Effect::ApplyFolder => folder::apply(&mut app),
                    Effect::Quit => return Ok(None),
                    Effect::Fetch => tasks.fetch(&app, &api),
                    Effect::Publish => match tasks.publish(&app) {
                        Ok(dest) => return Ok(Some(dest)),
                        Err(e) => {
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
    'retry: loop {
        screen.draw(|f| ui::message(f, "SpringKit", "Loading Spring Initializr...   Esc Quit"))?;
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
                            ui::message(f, "SpringKit · R Retry   Esc Quit", &format!("{e:#}"))
                        })?;
                        match input()? {
                            Input::Quit | Input::Key(Esc | Char('q')) => return Ok(None),
                            Input::Key(Char('r' | 'R') | Enter) => continue 'retry,
                            _ => {}
                        }
                    },
                }
            }
            if matches!(input()?, Input::Quit | Input::Key(Esc)) {
                return Ok(None);
            }
        }
    }
}
