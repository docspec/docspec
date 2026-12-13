//! First pass built on `serde_json`, as an alternative to the struson one in the crate root.
//!
//! It records exactly what [`super::index`] records: the header of every node
//! whose `type` or `level` follows its `children` or `value`, keyed by the
//! node's position in document order.

use core::fmt;
use std::io::{BufReader, Read};

use docspec_core::{Error, Result};
use serde::de::{self, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use super::{parse_err, Deferred, Header, Key, NodeKind};

/// State shared by every node visitor of one pass.
struct Ctx {
    ordinal: u64,
    deferred: Vec<Deferred>,
    max_deferred: usize,
    /// A `DocSpec` error raised inside a visitor, reported in place of serde's.
    failure: Option<Error>,
}

impl Ctx {
    fn fail<E>(&mut self, err: Error) -> E
    where
        E: de::Error,
    {
        self.failure = Some(err);
        E::custom("oxa first pass failed")
    }
}

/// Runs the first pass with `serde_json`.
pub(crate) fn index<R>(input: R, max_deferred: usize) -> Result<Vec<Deferred>>
where
    R: Read,
{
    let mut ctx = Ctx {
        ordinal: 0,
        deferred: Vec::new(),
        max_deferred,
        failure: None,
    };
    // serde_json reads byte by byte; std only makes that fast on an owned `BufReader`.
    let mut de = serde_json::Deserializer::from_reader(BufReader::new(input));
    let result = Node(&mut ctx).deserialize(&mut de).and_then(|()| de.end());
    if let Some(err) = ctx.failure.take() {
        return Err(err);
    }
    result.map_err(|err| Error::Json {
        message: err.to_string(),
        position: None,
    })?;
    // Nodes close child-first; the second pass meets them parent-first.
    ctx.deferred.sort_unstable_by_key(|entry| entry.ordinal);
    Ok(ctx.deferred)
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_identifier(KeyVisitor)
    }
}

struct KeyVisitor;

impl Visitor<'_> for KeyVisitor {
    type Value = Key;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object key")
    }

    fn visit_str<E>(self, v: &str) -> core::result::Result<Key, E>
    where
        E: de::Error,
    {
        Ok(Key::parse(v))
    }
}

impl<'de> Deserialize<'de> for NodeKind {
    fn deserialize<D>(deserializer: D) -> core::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_str(KindVisitor)
    }
}

struct KindVisitor;

impl Visitor<'_> for KindVisitor {
    type Value = NodeKind;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a node type string")
    }

    fn visit_str<E>(self, v: &str) -> core::result::Result<NodeKind, E>
    where
        E: de::Error,
    {
        Ok(NodeKind::parse(v))
    }
}

/// A node object: the root, or an object element of a `children` array.
struct Node<'a>(&'a mut Ctx);

impl<'de> DeserializeSeed<'de> for Node<'_> {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> core::result::Result<(), D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Node<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an oxa.dev node object")
    }

    fn visit_map<A>(self, mut map: A) -> core::result::Result<(), A::Error>
    where
        A: MapAccess<'de>,
    {
        let ctx = self.0;
        let ordinal = ctx.ordinal;
        ctx.ordinal = ctx.ordinal.saturating_add(1);
        let mut header = Header::default();
        let mut payload_seen = false;
        let mut late = false;
        while let Some(key) = map.next_key::<Key>()? {
            match key {
                Key::Type => {
                    header.kind = Some(map.next_value::<NodeKind>()?);
                    late |= payload_seen;
                }
                Key::Level => {
                    let raw = map.next_value::<serde_json::Number>()?;
                    let level = raw
                        .as_u64()
                        .and_then(|level| u8::try_from(level).ok())
                        .filter(|level| (1..=9).contains(level));
                    let Some(level) = level else {
                        let err = parse_err(format!("heading level must be 1-9, found {raw}"));
                        return Err(ctx.fail(err));
                    };
                    header.level = Some(level);
                    late |= payload_seen;
                }
                Key::Children => {
                    payload_seen = true;
                    map.next_value_seed(Children(&mut *ctx))?;
                }
                Key::Value => {
                    payload_seen = true;
                    map.next_value::<IgnoredAny>()?;
                }
                Key::Other => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        if let Err(err) = header.kind() {
            return Err(ctx.fail(err));
        }
        if late {
            if ctx.deferred.len() >= ctx.max_deferred {
                let err = parse_err(format!(
                    "more than {} nodes have their \"type\" after their content",
                    ctx.max_deferred
                ));
                return Err(ctx.fail(err));
            }
            ctx.deferred.push(Deferred { ordinal, header });
        }
        Ok(())
    }
}

/// A `children` array.
struct Children<'a>(&'a mut Ctx);

impl<'de> DeserializeSeed<'de> for Children<'_> {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> core::result::Result<(), D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Children<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a children array")
    }

    fn visit_seq<A>(self, mut seq: A) -> core::result::Result<(), A::Error>
    where
        A: SeqAccess<'de>,
    {
        while seq.next_element_seed(Element(&mut *self.0))?.is_some() {}
        Ok(())
    }
}

/// One element of a `children` array: a node if it is an object, otherwise ignored.
struct Element<'a>(&'a mut Ctx);

impl<'de> DeserializeSeed<'de> for Element<'_> {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> core::result::Result<(), D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Element<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("any JSON value")
    }

    fn visit_map<A>(self, map: A) -> core::result::Result<(), A::Error>
    where
        A: MapAccess<'de>,
    {
        Node(self.0).visit_map(map)
    }

    fn visit_seq<A>(self, mut seq: A) -> core::result::Result<(), A::Error>
    where
        A: SeqAccess<'de>,
    {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> core::result::Result<(), E>
    where
        E: de::Error,
    {
        Ok(())
    }

    fn visit_i64<E>(self, _: i64) -> core::result::Result<(), E>
    where
        E: de::Error,
    {
        Ok(())
    }

    fn visit_u64<E>(self, _: u64) -> core::result::Result<(), E>
    where
        E: de::Error,
    {
        Ok(())
    }

    fn visit_f64<E>(self, _: f64) -> core::result::Result<(), E>
    where
        E: de::Error,
    {
        Ok(())
    }

    fn visit_str<E>(self, _: &str) -> core::result::Result<(), E>
    where
        E: de::Error,
    {
        Ok(())
    }

    fn visit_unit<E>(self) -> core::result::Result<(), E>
    where
        E: de::Error,
    {
        Ok(())
    }
}
