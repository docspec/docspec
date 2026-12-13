//! Tokens from json-event-parser's pull reader.

use std::io::Read;

use docspec_core::{Error, Result};
use json_event_parser::{JsonEvent, ReaderJsonParser};

use super::tokens::{Token, Tokens};

/// json-event-parser over any reader. It buffers the input itself.
///
/// A single token (such as one text value) may be at most 16 MiB, the parser's default.
pub(crate) struct JepTokens<R>(ReaderJsonParser<R>)
where
    R: Read;

impl<R> JepTokens<R>
where
    R: Read,
{
    pub(crate) const fn new(read: R) -> Self {
        Self(ReaderJsonParser::new(read))
    }
}

impl<R> Tokens for JepTokens<R>
where
    R: Read,
{
    fn next_token(&mut self) -> Result<Option<Token<'_>>> {
        let Some(event) = self.0.parse_next() else {
            return Ok(None);
        };
        let event = event.map_err(|err| Error::Json {
            message: err.to_string(),
            position: None,
        })?;
        Ok(Some(match event {
            JsonEvent::StartObject => Token::StartObject,
            JsonEvent::EndObject => Token::EndObject,
            JsonEvent::StartArray => Token::StartArray,
            JsonEvent::EndArray => Token::EndArray,
            JsonEvent::ObjectKey(name) => Token::Key(name),
            JsonEvent::String(text) => Token::Str(text),
            JsonEvent::Number(raw) => Token::Number(raw),
            JsonEvent::Boolean(_) | JsonEvent::Null => Token::Literal,
        }))
    }
}
