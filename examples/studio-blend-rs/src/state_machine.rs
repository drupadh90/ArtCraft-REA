//! Clean-room deterministic state machine generated from `SpecManifest`.

use crate::error::CleanRoomError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Empty,
    HeaderParsed,
    Verified,
    Exported,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::HeaderParsed => "HeaderParsed",
            Self::Verified => "Verified",
            Self::Exported => "Exported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    EncodeDocument,
    ReadHeader,
    VerifyChunks,
}

impl Event {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EncodeDocument => "EncodeDocument",
            Self::ReadHeader => "ReadHeader",
            Self::VerifyChunks => "VerifyChunks",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateMachine {
    state: State,
    history: Vec<State>,
}

impl Default for StateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl StateMachine {
    pub fn new() -> Self {
        let initial = State::Empty;
        Self { state: initial, history: vec![initial] }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn history(&self) -> &[State] {
        &self.history
    }

    pub fn apply(&mut self, event: Event) -> Result<State, CleanRoomError> {
        let next = match (self.state, event) {
            (State::Empty, Event::ReadHeader) => State::HeaderParsed,
            (State::HeaderParsed, Event::VerifyChunks) => State::Verified,
            (State::Verified, Event::EncodeDocument) => State::Exported,
            _ => {
                return Err(CleanRoomError::InvalidTransition {
                    from: self.state.as_str(),
                    event: event.as_str(),
                });
            }
        };
        self.state = next;
        self.history.push(next);
        Ok(next)
    }
}
