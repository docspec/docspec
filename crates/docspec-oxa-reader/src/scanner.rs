//! A hand-written, non-validating JSON scanner for the first pass.
//!
//! It follows only what the first pass needs: nesting, keys, and the raw text
//! of short strings and numbers. It never unescapes or validates; the second
//! pass parses the input properly and reports malformed JSON.

use std::borrow::Cow;
use std::io::Read;

use docspec_core::{Error, Result};
use memchr::memchr2;

use super::tokens::{Token, Tokens};

/// How many bytes each read asks for.
const CHUNK: usize = 8 * 1024;

/// Strings and numbers longer than this come back empty.
///
/// shortcut: the first pass only reads keys, node types and levels, which are
/// all short, so longer text is skipped without being kept. A `type` written
/// with escape sequences is compared raw; unescape it if that ever matters.
const MAX_KEPT: usize = 64;

/// Scans JSON tokens from a reader in fixed-size chunks.
pub(crate) struct Scanner<R> {
    read: R,
    buf: Vec<u8>,
    pos: usize,
    end: usize,
    chunk: usize,
    /// For each open container, whether it is an object.
    in_object: Vec<bool>,
    expect_key: bool,
}

impl<R> Scanner<R>
where
    R: Read,
{
    pub(crate) const fn new(read: R) -> Self {
        Self::with_chunk(read, CHUNK)
    }

    const fn with_chunk(read: R, chunk: usize) -> Self {
        Self {
            read,
            buf: Vec::new(),
            pos: 0,
            end: 0,
            chunk,
            in_object: Vec::new(),
            expect_key: false,
        }
    }

    /// Drops the bytes before `keep`, then reads one more chunk after the rest.
    ///
    /// Returns false at the end of the input. Indices at or after `keep` move
    /// down by `keep`; `pos` is left for the caller to adjust.
    fn fill(&mut self, keep: usize) -> Result<bool> {
        self.buf.copy_within(keep..self.end, 0);
        self.end = self.end.saturating_sub(keep);
        let want = self.end.saturating_add(self.chunk);
        if self.buf.len() < want {
            // Sized once with room for a kept partial token, so the buffer never doubles.
            let size = want.max(self.chunk.saturating_add(MAX_KEPT).saturating_add(2));
            self.buf.reserve_exact(size.saturating_sub(self.buf.len()));
            self.buf.resize(size, 0);
        }
        let read = self
            .buf
            .get_mut(self.end..want)
            .map_or(Ok(0), |space| self.read.read(space))?;
        self.end = self.end.saturating_add(read);
        Ok(read > 0)
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.buf
            .get(..self.end)
            .and_then(|filled| filled.get(at))
            .copied()
    }

    /// The text of `start..stop`, or empty when it is too long or not UTF-8.
    fn text(&self, start: usize, stop: usize) -> Cow<'_, str> {
        if stop.saturating_sub(start) > MAX_KEPT {
            return Cow::Borrowed("");
        }
        let bytes = self.buf.get(start..stop).unwrap_or_default();
        Cow::Borrowed(core::str::from_utf8(bytes).unwrap_or_default())
    }

    /// Scans a string whose opening quote is at `pos`.
    fn string(&mut self) -> Result<Token<'_>> {
        let key = self.expect_key;
        self.expect_key = false;
        let mut start = self.pos.saturating_add(1);
        let mut at = start;
        let mut long = false;
        let stop = loop {
            let found = self
                .buf
                .get(at..self.end)
                .and_then(|rest| memchr2(b'"', b'\\', rest))
                .map(|offset| at.saturating_add(offset));
            if let Some(found) = found {
                if self.byte(found) == Some(b'"') {
                    break found;
                }
                // An escape: skip it and the byte after, once that byte is here.
                if found.saturating_add(1) < self.end {
                    at = found.saturating_add(2);
                    continue;
                }
                at = found;
            } else {
                at = self.end;
            }
            long |= at.saturating_sub(start) > MAX_KEPT;
            let keep = if long { at } else { start };
            if !self.fill(keep)? {
                return Err(truncated());
            }
            start = start.saturating_sub(keep);
            at = at.saturating_sub(keep);
        };
        self.pos = stop.saturating_add(1);
        let text = if long {
            Cow::Borrowed("")
        } else {
            self.text(start, stop)
        };
        Ok(if key {
            Token::Key(text)
        } else {
            Token::Str(text)
        })
    }

    /// Scans a number or literal starting at `pos`, up to the next delimiter.
    fn scalar(&mut self) -> Result<Token<'_>> {
        self.expect_key = false;
        let mut start = self.pos;
        let mut at = self.pos;
        let mut long = false;
        loop {
            match self.byte(at) {
                Some(b',' | b'}' | b']' | b':' | b' ' | b'\t' | b'\n' | b'\r') => break,
                Some(_) => at = at.saturating_add(1),
                None => {
                    long |= at.saturating_sub(start) > MAX_KEPT;
                    let keep = if long { at } else { start };
                    let more = self.fill(keep)?;
                    start = start.saturating_sub(keep);
                    at = at.saturating_sub(keep);
                    if !more {
                        break;
                    }
                }
            }
        }
        self.pos = at;
        let number = matches!(self.byte(start), Some(b'-' | b'0'..=b'9'));
        let text = if long {
            Cow::Borrowed("")
        } else {
            self.text(start, at)
        };
        Ok(if number {
            Token::Number(text)
        } else {
            Token::Literal
        })
    }
}

fn truncated() -> Error {
    Error::Json {
        message: "unexpected end of JSON input".to_owned(),
        position: None,
    }
}

impl<R> Tokens for Scanner<R>
where
    R: Read,
{
    fn next_token(&mut self) -> Result<Option<Token<'_>>> {
        loop {
            let Some(byte) = self.byte(self.pos) else {
                let keep = self.pos;
                let more = self.fill(keep)?;
                self.pos = 0;
                if !more {
                    return Ok(None);
                }
                continue;
            };
            let next = self.pos.saturating_add(1);
            let token = match byte {
                b'{' => {
                    self.in_object.push(true);
                    self.expect_key = true;
                    Token::StartObject
                }
                b'[' => {
                    self.in_object.push(false);
                    self.expect_key = false;
                    Token::StartArray
                }
                b'}' | b']' => {
                    self.in_object.pop();
                    self.expect_key = false;
                    if byte == b'}' {
                        Token::EndObject
                    } else {
                        Token::EndArray
                    }
                }
                b'"' => return self.string().map(Some),
                b',' => {
                    self.expect_key = self.in_object.last() == Some(&true);
                    self.pos = next;
                    continue;
                }
                b':' => {
                    self.expect_key = false;
                    self.pos = next;
                    continue;
                }
                b' ' | b'\t' | b'\n' | b'\r' => {
                    self.pos = next;
                    continue;
                }
                _ => return self.scalar().map(Some),
            };
            self.pos = next;
            return Ok(Some(token));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn describe(token: &Token<'_>) -> String {
        match token {
            Token::StartObject => "{".to_owned(),
            Token::EndObject => "}".to_owned(),
            Token::StartArray => "[".to_owned(),
            Token::EndArray => "]".to_owned(),
            Token::Key(text) => format!("key:{text}"),
            Token::Str(text) => format!("str:{text}"),
            Token::Number(text) => format!("num:{text}"),
            Token::Literal => "lit".to_owned(),
        }
    }

    fn scan(json: &str, chunk: usize) -> Vec<String> {
        let mut scanner = Scanner::with_chunk(Cursor::new(json.to_owned()), chunk);
        let mut tokens = Vec::new();
        while let Ok(Some(token)) = scanner.next_token() {
            tokens.push(describe(&token));
        }
        tokens
    }

    #[test]
    fn tokens_are_the_same_for_any_chunk_size() {
        let long = "x".repeat(MAX_KEPT + 1);
        let json = format!(
            r#" {{"type" : "Heading", "level":12, "a\"b":"c\\", "n":[true,null,-1.5e3], "long":"{long}", "k{long}":0}} "#
        );
        let expected: Vec<String> = [
            "{",
            "key:type",
            "str:Heading",
            "key:level",
            "num:12",
            r#"key:a\"b"#,
            r"str:c\\",
            "key:n",
            "[",
            "lit",
            "lit",
            "num:-1.5e3",
            "]",
            "key:long",
            "str:",
            "key:",
            "num:0",
            "}",
        ]
        .map(str::to_owned)
        .to_vec();
        for chunk in [1, 2, 3, 7, CHUNK] {
            assert_eq!(scan(&json, chunk), expected, "chunk size {chunk}");
        }
    }

    #[test]
    fn unterminated_string_is_an_error() {
        let mut scanner = Scanner::with_chunk(Cursor::new(r#"{"ty"#.to_owned()), 2);
        assert_eq!(
            scanner.next_token().map(|t| t.map(|t| describe(&t))).ok(),
            Some(Some("{".to_owned()))
        );
        assert_eq!(
            scanner
                .next_token()
                .map(|t| t.map(|t| describe(&t)))
                .map_err(|e| e.to_string()),
            Err("JSON error: unexpected end of JSON input".to_owned())
        );
    }
}
