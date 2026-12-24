//! UTF-8 text editing. The cursor always points to a character boundary.
use super::Key::{self, *};
use super::{App, Effect, Mode};

impl App {
    pub(super) fn edit(&mut self, k: Key) -> Effect {
        match k {
            Esc => self.mode = Mode::Browse,
            Enter => return self.commit(self.input.clone()),
            _ => edit_text(&mut self.input, &mut self.cursor, k),
        }
        Effect::None
    }
}

pub fn edit_text(input: &mut String, cursor: &mut usize, k: Key) {
    match k {
        Cursor(i) => *cursor = i,
        Clear => {
            input.clear();
            *cursor = 0;
        }
        Home => *cursor = 0,
        End => *cursor = input.len(),
        Left | Backspace if *cursor > 0 => {
            *cursor = input[..*cursor].char_indices().next_back().unwrap().0;
            if k == Backspace {
                input.remove(*cursor);
            }
        }
        Right if *cursor < input.len() => {
            *cursor += input[*cursor..].chars().next().unwrap().len_utf8()
        }
        Delete if *cursor < input.len() => {
            input.remove(*cursor);
        }
        Char(c) => {
            input.insert(*cursor, c);
            *cursor += c.len_utf8();
        }
        _ => {}
    }
}
