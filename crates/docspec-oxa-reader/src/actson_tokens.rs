//! Tokens from actson's push parser, fed from a buffered reader.

use std::borrow::Cow;
use std::io::{BufReader, Read};

use actson::feeder::BufReaderJsonFeeder;
use actson::{JsonEvent, JsonParser};
use docspec_core::{Error, Result};

use super::tokens::{Token, Tokens};

/// actson over any reader, refilling its feeder whenever it asks for more input.
pub(crate) struct ActsonTokens<R>(JsonParser<BufReaderJsonFeeder<R>>)
where
    R: Read;

impl<R> ActsonTokens<R>
where
    R: Read,
{
    pub(crate) fn new(read: R) -> Self {
        Self(JsonParser::new(BufReaderJsonFeeder::new(BufReader::new(
            read,
        ))))
    }

    /// The text of the string, key or number just parsed.
    fn current(&self) -> Result<Cow<'_, str>> {
        self.0
            .current_str()
            .map(Cow::Borrowed)
            .map_err(|err| json_err(&err))
    }
}

fn json_err(err: &dyn core::fmt::Display) -> Error {
    Error::Json {
        message: err.to_string(),
        position: None,
    }
}

impl<R> Tokens for ActsonTokens<R>
where
    R: Read,
{
    fn next_token(&mut self) -> Result<Option<Token<'_>>> {
        loop {
            let event = self.0.next_event().map_err(|err| json_err(&err))?;
            let token = match event {
                None => return Ok(None),
                Some(JsonEvent::NeedMoreInput) => {
                    self.0.feeder.fill_buf().map_err(|err| json_err(&err))?;
                    continue;
                }
                Some(JsonEvent::StartObject) => Token::StartObject,
                Some(JsonEvent::EndObject) => Token::EndObject,
                Some(JsonEvent::StartArray) => Token::StartArray,
                Some(JsonEvent::EndArray) => Token::EndArray,
                Some(JsonEvent::FieldName) => Token::Key(self.current()?),
                Some(JsonEvent::ValueString) => Token::Str(self.current()?),
                Some(JsonEvent::ValueInt | JsonEvent::ValueFloat) => Token::Number(self.current()?),
                Some(JsonEvent::ValueTrue | JsonEvent::ValueFalse | JsonEvent::ValueNull) => {
                    Token::Literal
                }
            };
            return Ok(Some(token));
        }
    }
}
