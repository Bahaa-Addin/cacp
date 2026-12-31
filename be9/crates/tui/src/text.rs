//! Fitting words into cells, and a one-line editor.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn width(s: &str) -> i32 {
    s.width() as i32
}

/// At most `w` cells, with an ellipsis when something was left out.
pub fn cut(s: &str, w: i32) -> String {
    if width(s) <= w {
        return s.to_string();
    }
    let mut out = String::new();
    let mut n = 0;
    for c in s.chars() {
        n += c.width().unwrap_or(0) as i32;
        if n > w - 1 {
            break;
        }
        out.push(c);
    }
    let mut out = out.trim_end().to_string();
    if w > 0 {
        out.push('…');
    }
    out
}

/// Breaks at spaces. A word wider than a line is split.
pub fn wrap(s: &str, w: i32) -> Vec<String> {
    let w = w.max(1);
    let mut out: Vec<String> = vec![];
    let mut line = String::new();
    for word in s.split_whitespace() {
        if !line.is_empty() && width(&line) + 1 + width(word) > w {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        for c in word.chars() {
            if width(&line) + c.width().unwrap_or(0) as i32 > w && !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            line.push(c);
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// [`wrap`], but never more than `max` lines. The last one shows that there was more.
pub fn wrap_max(s: &str, w: i32, max: usize) -> Vec<String> {
    let mut lines = wrap(s, w);
    if lines.len() > max {
        let rest = lines.split_off(max.saturating_sub(1)).join(" ");
        lines.push(cut(&rest, w));
        lines.truncate(max);
    }
    lines
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// "a", "a and b", "a, b and c".
pub fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

#[derive(Debug, Clone, Default)]
pub struct Input {
    pub text: String,
    /// Cursor, as a byte offset on a character boundary.
    pub pos: usize,
}

impl Input {
    pub fn insert(&mut self, s: &str) {
        let clean: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        self.text.insert_str(self.pos, &clean);
        self.pos += clean.len();
    }

    fn before(&self) -> usize {
        self.text[..self.pos].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self) -> usize {
        self.text[self.pos..].chars().next().map_or(self.pos, |c| self.pos + c.len_utf8())
    }

    pub fn key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('u') if ctrl => {
                self.text.drain(..self.pos);
                self.pos = 0;
            }
            KeyCode::Char('w') if ctrl => {
                let head = self.text[..self.pos].trim_end();
                let from = head.char_indices().rev().find(|(_, c)| c.is_whitespace()).map_or(0, |(i, c)| i + c.len_utf8());
                self.text.drain(from..self.pos);
                self.pos = from;
            }
            KeyCode::Char('a') if ctrl => self.pos = 0,
            KeyCode::Char('e') if ctrl => self.pos = self.text.len(),
            KeyCode::Char(c) if !ctrl => self.insert(c.encode_utf8(&mut [0; 4])),
            KeyCode::Backspace => {
                let from = self.before();
                self.text.drain(from..self.pos);
                self.pos = from;
            }
            KeyCode::Delete => {
                let to = self.after();
                self.text.drain(self.pos..to);
            }
            KeyCode::Left => self.pos = self.before(),
            KeyCode::Right => self.pos = self.after(),
            KeyCode::Home => self.pos = 0,
            KeyCode::End => self.pos = self.text.len(),
            _ => {}
        }
    }
}
