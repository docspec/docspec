//! First and second passes written once against a flat token stream.
//!
//! json-event-parser, actson and the hand-written scanner all produce tokens
//! rather than a pull API with `skip_value`, so they share this code.

use std::borrow::Cow;

use docspec_core::{Error, Event, EventSource, Result};

use super::{end, parse_err, parse_level, start, Deferred, Frame, Header, Key, NodeKind, Queue};

/// One JSON token.
pub(crate) enum Token<'a> {
    StartObject,
    EndObject,
    StartArray,
    EndArray,
    Key(Cow<'a, str>),
    Str(Cow<'a, str>),
    /// A number, as written in the source.
    Number(Cow<'a, str>),
    /// `true`, `false` or `null`.
    Literal,
}

/// A source of JSON tokens.
pub(crate) trait Tokens {
    /// Returns the next token, or `None` at the end of the input.
    fn next_token(&mut self) -> Result<Option<Token<'_>>>;
}

/// The deepest JSON nesting accepted, the same as struson's default.
pub(crate) const MAX_NESTING: usize = 128;

/// Counts open containers and enforces [`MAX_NESTING`].
#[derive(Default)]
struct Depth(usize);

impl Depth {
    fn track(&mut self, token: &Token<'_>) -> Result<()> {
        match token {
            Token::StartObject | Token::StartArray => {
                self.0 = self.0.saturating_add(1);
                if self.0 > MAX_NESTING {
                    return Err(json_err(format!(
                        "maximum nesting depth {MAX_NESTING} exceeded"
                    )));
                }
            }
            Token::EndObject | Token::EndArray => self.0 = self.0.saturating_sub(1),
            Token::Key(_) | Token::Str(_) | Token::Number(_) | Token::Literal => {}
        }
        Ok(())
    }
}

const fn json_err(message: String) -> Error {
    Error::Json {
        message,
        position: None,
    }
}

const fn is_container(token: &Token<'_>) -> bool {
    matches!(token, Token::StartObject | Token::StartArray)
}

/// Reads the value of a `type` or `level` key into a header.
fn read_header(header: &mut Header, key: Key, token: &Token<'_>) -> Result<()> {
    match (key, token) {
        (Key::Type, Token::Str(name)) => header.kind = Some(NodeKind::parse(name)),
        (Key::Type, _) => return Err(parse_err("\"type\" must be a string".to_owned())),
        (_, Token::Number(raw)) => header.level = Some(parse_level(raw)?),
        _ => return Err(parse_err("\"level\" must be a number".to_owned())),
    }
    Ok(())
}

fn children_not_array() -> Error {
    parse_err("\"children\" must be an array".to_owned())
}

fn not_an_object() -> Error {
    parse_err("the root must be a JSON object".to_owned())
}

fn truncated() -> Error {
    json_err("unexpected end of JSON input".to_owned())
}

/// What the token at the top of the stack belongs to.
enum Ctx<N> {
    /// A node object; `pending` is the key whose value comes next.
    Node { node: N, pending: Option<Key> },
    /// A `children` array.
    Children,
    /// A value being skipped, with its open container count.
    Skip(usize),
}

/// An open node during the first pass.
struct IndexNode {
    ordinal: u64,
    header: Header,
    payload_seen: bool,
    late: bool,
}

/// What to do with the stack once a token has been handled.
enum Step<N> {
    Stay,
    Push(Ctx<N>),
    Pop,
}

/// First pass over tokens: the same rules as the struson and serde first passes.
pub(crate) fn index<T>(mut tokens: T, max_deferred: usize) -> Result<Vec<Deferred>>
where
    T: Tokens,
{
    let mut depth = Depth::default();
    let mut stack: Vec<Ctx<IndexNode>> = Vec::new();
    let mut deferred = Vec::new();
    let mut ordinal = 0u64;
    let mut begun = false;
    let open = |counter: &mut u64| {
        let node = IndexNode {
            ordinal: *counter,
            header: Header::default(),
            payload_seen: false,
            late: false,
        };
        *counter = counter.saturating_add(1);
        Ctx::Node {
            node,
            pending: None,
        }
    };
    while let Some(token) = tokens.next_token()? {
        depth.track(&token)?;
        let Some(top) = stack.last_mut() else {
            // After the root, only a non-validating scanner gets here; pass 2 rejects it.
            if !begun {
                if !matches!(token, Token::StartObject) {
                    return Err(not_an_object());
                }
                begun = true;
                stack.push(open(&mut ordinal));
            }
            continue;
        };
        let step = match top {
            Ctx::Skip(open_count) => skip_step(open_count, &token),
            Ctx::Children => match token {
                Token::StartObject => Step::Push(open(&mut ordinal)),
                Token::StartArray => Step::Push(Ctx::Skip(1)),
                Token::EndArray => Step::Pop,
                _ => Step::Stay,
            },
            Ctx::Node { node, pending } => match pending.take() {
                None => match token {
                    Token::Key(name) => {
                        *pending = Some(Key::parse(&name));
                        Step::Stay
                    }
                    Token::EndObject => {
                        node.header.kind()?;
                        if node.late {
                            if deferred.len() >= max_deferred {
                                return Err(parse_err(format!(
                                    "more than {max_deferred} nodes have their \"type\" after their content"
                                )));
                            }
                            deferred.push(Deferred {
                                ordinal: node.ordinal,
                                header: node.header,
                            });
                        }
                        Step::Pop
                    }
                    _ => Step::Stay,
                },
                Some(key @ (Key::Type | Key::Level)) => {
                    read_header(&mut node.header, key, &token)?;
                    node.late |= node.payload_seen;
                    Step::Stay
                }
                Some(Key::Children) => {
                    if !matches!(token, Token::StartArray) {
                        return Err(children_not_array());
                    }
                    node.payload_seen = true;
                    Step::Push(Ctx::Children)
                }
                Some(key @ (Key::Value | Key::Other)) => {
                    node.payload_seen |= matches!(key, Key::Value);
                    skip_value(&token)
                }
            },
        };
        apply(&mut stack, step);
    }
    if !begun || !stack.is_empty() {
        return Err(truncated());
    }
    // Nodes close child-first; the second pass meets them parent-first.
    deferred.sort_unstable_by_key(|entry| entry.ordinal);
    Ok(deferred)
}

fn skip_step<N>(open_count: &mut usize, token: &Token<'_>) -> Step<N> {
    match token {
        Token::StartObject | Token::StartArray => *open_count = open_count.saturating_add(1),
        Token::EndObject | Token::EndArray => {
            *open_count = open_count.saturating_sub(1);
            if *open_count == 0 {
                return Step::Pop;
            }
        }
        Token::Key(_) | Token::Str(_) | Token::Number(_) | Token::Literal => {}
    }
    Step::Stay
}

/// Skips a value: a container is skipped token by token, a scalar is already consumed.
const fn skip_value<N>(token: &Token<'_>) -> Step<N> {
    if is_container(token) {
        Step::Push(Ctx::Skip(1))
    } else {
        Step::Stay
    }
}

fn apply<N>(stack: &mut Vec<Ctx<N>>, step: Step<N>) {
    match step {
        Step::Stay => {}
        Step::Push(ctx) => stack.push(ctx),
        Step::Pop => {
            stack.pop();
        }
    }
}

/// Second pass over tokens, emitting events.
pub(crate) struct TokenPass2<T> {
    tokens: T,
    queue: Queue,
    stack: Vec<Ctx<Frame>>,
    depth: Depth,
    begun: bool,
    /// An end event that follows a start event produced by the same token.
    queued: Option<Event>,
}

/// A node to open, placed on the stack after the borrow of its parent ends.
enum Action {
    Step(Step<Frame>),
    OpenChild,
}

impl<T> TokenPass2<T> {
    pub(crate) fn new(tokens: T, queue: Queue) -> Self {
        Self {
            tokens,
            queue,
            stack: Vec::new(),
            depth: Depth::default(),
            begun: false,
            queued: None,
        }
    }

    /// The recorded headers this pass consumes.
    pub(crate) const fn queue(&self) -> &Queue {
        &self.queue
    }

    /// The number of open containers the pass is tracking.
    pub(crate) fn depth(&self) -> usize {
        self.stack.len()
    }

    /// Whether the innermost open node emits events.
    fn parent_emits(&self) -> bool {
        self.stack
            .iter()
            .rev()
            .find_map(|ctx| match ctx {
                Ctx::Node { node, .. } => Some(node.emit),
                Ctx::Children | Ctx::Skip(_) => None,
            })
            .unwrap_or(true)
    }
}

impl<T> EventSource for TokenPass2<T>
where
    T: Tokens,
{
    fn next_event(&mut self) -> Result<Option<Event>> {
        if let Some(event) = self.queued.take() {
            return Ok(Some(event));
        }
        loop {
            let Some(token) = self.tokens.next_token()? else {
                if !self.begun || !self.stack.is_empty() {
                    return Err(truncated());
                }
                return Ok(None);
            };
            self.depth.track(&token)?;
            let root = self.stack.len() == 1;
            let Some(top) = self.stack.last_mut() else {
                // The validating parsers reject anything after the root themselves.
                if !self.begun {
                    if !matches!(token, Token::StartObject) {
                        return Err(not_an_object());
                    }
                    self.begun = true;
                    let frame = Frame::open(&mut self.queue, true);
                    self.stack.push(Ctx::Node {
                        node: frame,
                        pending: None,
                    });
                }
                continue;
            };
            let mut event = None;
            let action = match top {
                Ctx::Skip(open_count) => Action::Step(skip_step(open_count, &token)),
                Ctx::Children => match token {
                    Token::StartObject => Action::OpenChild,
                    Token::StartArray => Action::Step(Step::Push(Ctx::Skip(1))),
                    Token::EndArray => Action::Step(Step::Pop),
                    _ => Action::Step(Step::Stay),
                },
                Ctx::Node { node, pending } => match pending.take() {
                    None => match token {
                        Token::Key(name) => {
                            *pending = Some(Key::parse(&name));
                            Action::Step(Step::Stay)
                        }
                        Token::EndObject => {
                            // A node without payload starts and ends on this token.
                            event = start(node, root)?;
                            match (event.is_some(), end(node)?) {
                                (true, end_event) => self.queued = end_event,
                                (false, end_event) => event = end_event,
                            }
                            Action::Step(Step::Pop)
                        }
                        _ => Action::Step(Step::Stay),
                    },
                    Some(key @ (Key::Type | Key::Level)) => {
                        // Re-reading a recorded header yields the same values.
                        read_header(&mut node.header, key, &token)?;
                        Action::Step(Step::Stay)
                    }
                    Some(Key::Children) => {
                        if !matches!(token, Token::StartArray) {
                            return Err(children_not_array());
                        }
                        event = start(node, root)?;
                        Action::Step(Step::Push(Ctx::Children))
                    }
                    Some(Key::Value) => {
                        event = start(node, root)?;
                        match token {
                            Token::Str(text)
                                if node.emit && node.header.kind == Some(NodeKind::Text) =>
                            {
                                event = Some(Event::Text {
                                    content: text.into_owned(),
                                });
                                Action::Step(Step::Stay)
                            }
                            other => Action::Step(skip_value(&other)),
                        }
                    }
                    Some(Key::Other) => Action::Step(skip_value(&token)),
                },
            };
            match action {
                Action::Step(step) => apply(&mut self.stack, step),
                Action::OpenChild => {
                    let parent_emits = self.parent_emits();
                    let frame = Frame::open(&mut self.queue, parent_emits);
                    self.stack.push(Ctx::Node {
                        node: frame,
                        pending: None,
                    });
                }
            }
            if event.is_some() {
                return Ok(event);
            }
        }
    }
}
