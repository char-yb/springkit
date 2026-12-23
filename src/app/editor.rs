//! UTF-8 text editing. The cursor always points to a character boundary.
use super::Key::{self, *};
use super::{App, Effect, Mode};

impl App {
    pub(super) fn edit(&mut self, k: Key) -> Effect {
        match k {
            Clear => {
                self.input.clear();
                self.cursor = 0;
            }
            Esc => self.mode = Mode::Browse,
            Enter => return self.commit(self.input.clone()),
            Home => self.cursor = 0,
            End => self.cursor = self.input.len(),
            Left | Backspace if self.cursor > 0 => {
                self.cursor = self.input[..self.cursor]
                    .char_indices()
                    .next_back()
                    .unwrap()
                    .0;
                if k == Backspace {
                    self.input.remove(self.cursor);
                }
            }
            Right if self.cursor < self.input.len() => {
                self.cursor += self.input[self.cursor..].chars().next().unwrap().len_utf8()
            }
            Delete if self.cursor < self.input.len() => {
                self.input.remove(self.cursor);
            }
            Char(c) => {
                self.input.insert(self.cursor, c);
                self.cursor += c.len_utf8();
            }
            _ => {}
        }
        Effect::None
    }
}
