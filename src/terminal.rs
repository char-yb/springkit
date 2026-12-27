use crate::app::Key;
use anyhow::{Result, ensure};
use crossterm::{
    cursor::{Hide, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{
    io::{self, IsTerminal, Stdout},
    time::Duration,
};

pub type Screen = Terminal<CrosstermBackend<Stdout>>;
pub struct Session;

impl Session {
    pub fn enter() -> Result<(Self, Screen)> {
        ensure!(
            io::stdin().is_terminal() && io::stdout().is_terminal(),
            "Run SpringKit directly in an interactive terminal without pipes or redirection."
        );
        enable_raw_mode()?;
        let guard = Self;
        execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture, Hide)?;
        Ok((guard, Terminal::new(CrosstermBackend::new(io::stdout()))?))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(
            io::stdout(),
            DisableMouseCapture,
            LeaveAlternateScreen,
            Show
        );
    }
}

pub enum Input {
    Quit,
    Resize,
    Key(Key),
    Idle,
}

pub fn input(targets: &crate::ui::Targets) -> io::Result<Input> {
    if !event::poll(Duration::from_millis(45))? {
        return Ok(Input::Idle);
    }
    Ok(match event::read()? {
        Event::Resize(..) => Input::Resize,
        Event::Mouse(m) if m.modifiers.is_empty() => {
            let point = (m.column, m.row).into();
            match m.kind {
                MouseEventKind::Down(MouseButton::Left) => targets.click(point),
                MouseEventKind::ScrollUp => targets.scroll(point, false),
                MouseEventKind::ScrollDown => targets.scroll(point, true),
                _ => None,
            }
            .map_or(Input::Idle, Input::Key)
        }
        Event::Key(k) if k.kind == KeyEventKind::Press => match (k.modifiers, k.code) {
            (KeyModifiers::CONTROL, KeyCode::Char('c' | 'C')) => Input::Quit,
            (KeyModifiers::CONTROL, KeyCode::Char('r' | 'R')) => Input::Key(Key::Review),
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => Input::Key(Key::Clear),
            _ if k
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                Input::Idle
            }
            _ => Input::Key(match k.code {
                KeyCode::Tab | KeyCode::BackTab => Key::Tab,
                KeyCode::Char(c) if !c.is_control() => Key::Char(c),
                KeyCode::Up => Key::Up,
                KeyCode::Down => Key::Down,
                KeyCode::Left => Key::Left,
                KeyCode::Right => Key::Right,
                KeyCode::Enter => Key::Enter,
                KeyCode::Esc => Key::Esc,
                KeyCode::Home => Key::Home,
                KeyCode::End => Key::End,
                KeyCode::Backspace => Key::Backspace,
                KeyCode::Delete => Key::Delete,
                _ => return Ok(Input::Idle),
            }),
        },
        _ => Input::Idle,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn restores_terminal_on_panic() {
        // Run in a child PTY so this test never changes the developer's terminal.
        const CHILD: &str = "SPRINGKIT_PTY_TEST";
        if std::env::var_os(CHILD).is_some() {
            let session = Session::enter().unwrap();
            assert!(crossterm::terminal::is_raw_mode_enabled().unwrap());
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let _session = session;
                panic!("simulated render failure");
            }));
            assert!(result.is_err());
            assert!(!crossterm::terminal::is_raw_mode_enabled().unwrap());
            println!("terminal restored");
            return;
        }
        let binary = std::env::current_exe().unwrap();
        let mut command = Command::new("script");
        command.env(CHILD, binary).stdin(Stdio::null());
        #[cfg(target_os = "macos")]
        command
            .args(["-q", "/dev/null"])
            .arg(std::env::current_exe().unwrap())
            .args(["restores_terminal_on_panic", "--nocapture"]);
        #[cfg(target_os = "linux")]
        command.args([
            "-qec",
            r#""$SPRINGKIT_PTY_TEST" restores_terminal_on_panic --nocapture"#,
            "/dev/null",
        ]);
        let result = command.output().unwrap();
        let output = String::from_utf8_lossy(&result.stdout);
        assert!(
            output.contains("terminal restored")
                && output.contains("\x1b[?1006h")
                && output.contains("\x1b[?1006l")
                && output.contains("\x1b[?1049l")
                && output.contains("\x1b[?25h"),
            "{output} {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
