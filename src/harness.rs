//! The run loop: a pure state machine that folds decisions until the agent
//! replies or a step budget is exhausted.

use crate::agent::{Agent, Decision};
use crate::message::{Conversation, Message};
use crate::tool::Toolbox;

/// How a [`Run`] ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The agent produced a final answer.
    Replied(String),
    /// The loop hit `max_steps` without a reply.
    Exhausted,
}

/// Cost estimate for a completed [`Run`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usage {
    /// Number of planner turns taken (equals `Run.steps`).
    pub steps: usize,
    /// Total tool invocations (each call in a `UseTools` batch is counted separately).
    pub tool_calls: usize,
    /// Sum of `content.len()` across all messages in the final conversation.
    pub chars: usize,
}

/// The full result of a run: the transcript, the outcome, the step count, and usage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub conversation: Conversation,
    pub outcome: Outcome,
    pub steps: usize,
    pub usage: Usage,
}

/// Advance the conversation by exactly one decision.
///
/// Pure: returns `(next_conversation, reply, tool_calls_made)`.
/// `reply` is `Some(answer)` when the agent chose to reply (signalling the loop
/// to stop), `None` when it used a tool.  `tool_calls_made` is 0 for a reply,
/// 1 for `UseTool`, and the batch size for `UseTools`.
fn step(
    agent: &Agent,
    tools: &Toolbox,
    conversation: Conversation,
) -> (Conversation, Option<String>, usize) {
    match agent.decide(&conversation) {
        Decision::Reply(answer) => {
            let next = conversation.with(Message::assistant(answer.clone()));
            (next, Some(answer), 0)
        }
        Decision::UseTool { tool, input } => {
            let obs_list = tools.invoke_observations(&tool, &input);
            let next = obs_list.iter().fold(
                conversation.with(Message::assistant(format!("call {tool}({input})"))),
                |conv, obs| conv.with(Message::tool(obs.clone())),
            );
            (next, None, 1)
        }
        Decision::UseTools(calls) => {
            let n = calls.len();
            let label = calls
                .iter()
                .map(|c| format!("call {}({})", c.tool, c.input))
                .collect::<Vec<_>>()
                .join(", ");
            let with_label = conversation.with(Message::assistant(label));
            let next = calls.iter().fold(with_label, |conv, call| {
                let obs_list = tools.invoke_observations(&call.tool, &call.input);
                obs_list
                    .iter()
                    .fold(conv, |c, obs| c.with(Message::tool(obs.clone())))
            });
            (next, None, n)
        }
    }
}

fn chars(conversation: &Conversation) -> usize {
    conversation
        .messages()
        .iter()
        .map(|m| m.content.len())
        .sum()
}

/// Run the agent to completion, or until `max_steps`.
///
/// Seeds the conversation with the system prompt and the user's task, then
/// folds [`step`] until the agent replies.
pub fn run(agent: &Agent, tools: &Toolbox, task: impl Into<String>, max_steps: usize) -> Run {
    let mut conversation = Conversation::new()
        .with(Message::system(agent.system_prompt.clone()))
        .with(Message::user(task));

    let mut tool_calls = 0usize;

    for steps in 1..=max_steps {
        let (next, reply, calls) = step(agent, tools, conversation);
        conversation = next;
        tool_calls += calls;
        if let Some(answer) = reply {
            return Run {
                usage: Usage {
                    steps,
                    tool_calls,
                    chars: chars(&conversation),
                },
                conversation,
                outcome: Outcome::Replied(answer),
                steps,
            };
        }
    }

    Run {
        usage: Usage {
            steps: max_steps,
            tool_calls,
            chars: chars(&conversation),
        },
        conversation,
        outcome: Outcome::Exhausted,
        steps: max_steps,
    }
}
