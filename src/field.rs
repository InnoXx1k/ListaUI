//! The text that the user writes into a panel, with the caret and the selection.

use std::ops::{Deref, Range};

/// How the caret moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}

/// Places are counted in bytes and always lie between two characters.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Field {
    text: String,
    caret: usize,
    /// Where the selection starts; the same as the caret when nothing is selected.
    anchor: usize,
    past: Vec<(String, usize)>,
    future: Vec<(String, usize)>,
    /// Letters written one after another are taken back together.
    writes: bool,
}

impl Deref for Field {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl Field {
    /// A name to change: all of it is selected, so that writing replaces it.
    pub fn selected(text: String) -> Self {
        Self {
            caret: text.len(),
            text,
            ..Self::default()
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection()]
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len());
        self.writes = false;
    }

    /// The word around the caret, also when the caret is right behind it.
    pub fn select_word(&mut self) {
        let (before, after) = self.text.split_at(self.caret);
        let sides = [before.chars().next_back(), after.chars().next()];
        let kind = sides.into_iter().flatten().map(kind_of).max();
        let same = |letter: &char| Some(kind_of(*letter)) == kind;
        let length = |letter: char| letter.len_utf8();
        let before: usize = before.chars().rev().take_while(same).map(length).sum();
        let after: usize = after.chars().take_while(same).map(length).sum();
        self.anchor = self.caret - before;
        self.caret += after;
    }

    /// `selects` keeps the other end of the selection where it is.
    pub fn go(&mut self, way: Way, selects: bool) {
        let selection = self.selection();
        let to = match way {
            // Without Shift the caret goes to the end of what was selected.
            Way::Left if !selects && !selection.is_empty() => selection.start,
            Way::Right if !selects && !selection.is_empty() => selection.end,
            _ => self.place(way),
        };
        self.go_to(to, selects);
    }

    pub fn go_to(&mut self, place: usize, selects: bool) {
        self.caret = place;
        if !selects {
            self.anchor = place;
        }
        self.writes = false;
    }

    /// Replaces the selection.
    pub fn write(&mut self, text: &str) {
        let space = text.chars().all(char::is_whitespace);
        if !self.writes || space || !self.selection().is_empty() {
            self.remember();
        }
        self.replace(self.selection(), text);
        self.writes = true;
    }

    /// Deletes the selection, or up to where the caret would go. Returns false
    /// when there is nothing to delete.
    pub fn delete(&mut self, way: Way) -> bool {
        let selection = self.selection();
        let range = if selection.is_empty() {
            let to = self.place(way);
            self.caret.min(to)..self.caret.max(to)
        } else {
            selection
        };
        if range.is_empty() {
            return false;
        }
        self.remember();
        self.replace(range, "");
        self.writes = false;
        true
    }

    pub fn undo(&mut self) {
        if let Some(before) = self.past.pop() {
            let now = self.restore(before);
            self.future.push(now);
        }
    }

    pub fn redo(&mut self) {
        if let Some(after) = self.future.pop() {
            let now = self.restore(after);
            self.past.push(now);
        }
    }

    fn remember(&mut self) {
        self.past.push((self.text.clone(), self.caret));
        self.future.clear();
    }

    fn restore(&mut self, (text, caret): (String, usize)) -> (String, usize) {
        let now = (std::mem::replace(&mut self.text, text), self.caret);
        self.go_to(caret, false);
        now
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        self.caret = range.start + text.len();
        self.anchor = self.caret;
        self.text.replace_range(range, text);
    }

    fn place(&self, way: Way) -> usize {
        let (before, after) = self.text.split_at(self.caret);
        match way {
            Way::Left => self.caret - before.chars().next_back().map_or(0, char::len_utf8),
            Way::Right => self.caret + after.chars().next().map_or(0, char::len_utf8),
            Way::WordLeft => {
                let word = before.trim_end();
                let kind = word.chars().next_back().map(kind_of);
                word.trim_end_matches(|letter| Some(kind_of(letter)) == kind)
                    .len()
            }
            Way::WordRight => {
                let kind = after.chars().next().map(kind_of);
                let rest = after.trim_start_matches(|letter| Some(kind_of(letter)) == kind);
                self.text.len() - rest.trim_start().len()
            }
            Way::Start => 0,
            Way::End => self.text.len(),
        }
    }
}

/// Letters, signs and spaces make different words, the first ones matter most.
fn kind_of(letter: char) -> u8 {
    match letter {
        _ if letter.is_whitespace() => 0,
        _ if letter.is_alphanumeric() || letter == '_' => 2,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(text: &str) -> Field {
        let mut field = Field::default();
        field.write(text);
        field
    }

    #[test]
    fn writing_replaces_the_selection() {
        let mut field = field("příliš žluťoučký");
        field.select_all();
        assert_eq!(field.selected_text(), "příliš žluťoučký");
        field.write("k");
        field.write("ůň");
        assert_eq!(&*field, "kůň");
        field.undo();
        assert_eq!(&*field, "příliš žluťoučký");
        field.redo();
        assert_eq!(&*field, "kůň");
    }

    #[test]
    fn the_caret_moves_by_letters_and_words() {
        let mut field = field("žlutý kůň, pes");
        field.go(Way::WordLeft, false);
        field.go(Way::WordLeft, true);
        assert_eq!(field.selected_text(), ", ");
        field.go(Way::Left, false);
        field.go(Way::Left, true);
        assert_eq!(field.selected_text(), "ň");
        field.go(Way::Start, false);
        field.go(Way::WordRight, true);
        assert_eq!(field.selected_text(), "žlutý ");
        field.go(Way::Right, false);
        field.select_word();
        assert_eq!(field.selected_text(), "kůň");
        field.go(Way::Start, false);
        field.go_to("žlutý".len(), false);
        field.select_word();
        assert_eq!(field.selected_text(), "žlutý");
    }

    #[test]
    fn deleting_by_letters_and_words() {
        let mut field = field("jedna dvě tři");
        assert!(!field.delete(Way::Right));
        assert!(field.delete(Way::WordLeft));
        assert!(field.delete(Way::Left));
        assert_eq!(&*field, "jedna dvě");
        field.go(Way::Start, false);
        assert!(!field.delete(Way::Left));
        assert!(field.delete(Way::Right));
        assert_eq!(&*field, "edna dvě");
        field.undo();
        assert_eq!(&*field, "jedna dvě");
    }
}
