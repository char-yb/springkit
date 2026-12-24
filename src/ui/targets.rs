//! Hit regions belong to one rendered frame, including its current scroll offsets.
use crate::app::Key;
use ratatui::layout::{Position, Rect};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Default)]
pub struct Targets {
    clicks: Vec<(Rect, Key)>,
    wheels: Vec<(Rect, Key, Key)>,
}

impl Targets {
    pub fn add(&mut self, area: Rect, key: Key) {
        self.clicks.push((area, key));
    }

    pub fn wheel(&mut self, area: Rect, up: Key, down: Key) {
        self.wheels.push((area, up, down));
    }

    pub fn pane(&mut self, area: Rect, dependencies: bool) {
        let key = |down| Key::PaneScroll { dependencies, down };
        self.wheel(area, key(false), key(true));
    }

    pub fn scroll(&self, point: Position, down: bool) -> Option<Key> {
        self.wheels
            .iter()
            .find(|(r, _, _)| r.contains(point))
            .map(|&(_, up, next)| if down { next } else { up })
    }

    pub fn click(&self, point: Position) -> Option<Key> {
        self.clicks
            .iter()
            .rev()
            .find(|(r, _)| r.contains(point))
            .map(|&(_, k)| k)
    }

    // Bind only fully visible labels. Spaces between controls stay inert.
    pub fn labels(&mut self, area: Rect, text: &str, actions: &[(&str, Key)]) {
        for &(label, key) in actions {
            if let Some((prefix, _)) = text.split_once(label) {
                let x = prefix.width() as u16;
                let width = label.width() as u16;
                if x + width <= area.width && area.height > 0 {
                    self.add(Rect::new(area.x + x, area.y, width, 1), key);
                }
            }
        }
    }

    // Only static hints use this convention. Never interpret server text as controls.
    pub fn shortcuts(&mut self, area: Rect, hints: &'static str) {
        use Key::*;
        for label in hints.split("  ").map(str::trim) {
            let key = match label.split_whitespace().next() {
                Some("↑↓") => {
                    self.labels(area, hints, &[("↑", Up), ("↓", Down)]);
                    continue;
                }
                Some("←→") => {
                    self.labels(area, hints, &[("←", Left), ("→", Right)]);
                    continue;
                }
                Some("←") => Left,
                Some("→") => Right,
                Some("Tab") => Tab,
                Some("Enter") => Enter,
                Some("Esc" | "N/Esc") => Esc,
                Some("Y") => Char('y'),
                Some("S") => Char('s'),
                Some("P") => Char('p'),
                Some("/") => Char('/'),
                Some("Space") => Char(' '),
                _ => continue,
            };
            self.labels(area, hints, &[(label, key)]);
        }
    }

    pub fn editor(&mut self, area: Rect, text: &str, cursor: usize) -> String {
        let before = super::tail(&text[..cursor], area.width.saturating_sub(1) as usize);
        let start = cursor - before.len();
        let mut x = area.x;
        self.add(area, Key::End);
        for (i, c) in text[start..].char_indices() {
            if i + start == cursor {
                self.add(Rect::new(x, area.y, 1, 1), Key::Cursor(cursor));
                x += 1;
            }
            if x >= area.right() {
                break;
            }
            let width = c.width().unwrap_or(0) as u16;
            self.add(
                Rect::new(x, area.y, width.min(area.right() - x), 1),
                Key::Cursor(i + start),
            );
            x += width;
        }
        format!("{before}▏{}", &text[cursor..])
    }
}
