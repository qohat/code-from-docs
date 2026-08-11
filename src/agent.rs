//! The agent's decision function and configuration.

use crate::message::Conversation;

/// A single tool invocation, used inside [`Decision::UseTools`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub tool: String,
    pub input: String,
}

/// What the agent decides to do after observing the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Emit a final reply and stop the loop.
    Reply(String),
    /// Invoke a single tool with the given input, then continue looping.
    UseTool { tool: String, input: String },
    /// Invoke several tools left-to-right, appending all observations before
    /// the next planner turn.  A failing call becomes an error observation and
    /// does not abort the batch.
    UseTools(Vec<Call>),
}

/// The single seam where a real LLM can plug in.
///
/// Any type implementing this trait can back an [`Agent`]: a bare `fn` pointer,
/// a closure, a `FnPlanner` wrapper, or a future network-backed struct — as long
/// as it remains free of I/O inside the core modules.
pub trait Provider {
    fn plan(&self, conversation: &Conversation) -> Decision;
}

/// Blanket impl so bare `fn` pointers and closures implement [`Provider`]
/// without an explicit wrapper.
impl<F: Fn(&Conversation) -> Decision> Provider for F {
    fn plan(&self, conversation: &Conversation) -> Decision {
        self(conversation)
    }
}

/// Named adapter that wraps a `fn` pointer and implements [`Provider`].
///
/// Use this when you need an explicit, nameable provider type rather than
/// relying on the blanket impl.
pub struct FnPlanner(pub fn(&Conversation) -> Decision);

impl Provider for FnPlanner {
    fn plan(&self, conversation: &Conversation) -> Decision {
        (self.0)(conversation)
    }
}

/// `Planner` is kept as a type alias for backwards compatibility.
pub type Planner = fn(&Conversation) -> Decision;

/// Immutable agent definition, generic over any [`Provider`] implementation.
pub struct Agent<P: Provider> {
    pub name: String,
    pub system_prompt: String,
    pub planner: P,
}

impl<P: Provider> Agent<P> {
    pub fn new(name: impl Into<String>, system_prompt: impl Into<String>, planner: P) -> Self {
        Self {
            name: name.into(),
            system_prompt: system_prompt.into(),
            planner,
        }
    }

    /// Ask the provider what to do next given `conversation`.
    pub fn decide(&self, conversation: &Conversation) -> Decision {
        self.planner.plan(conversation)
    }
}
