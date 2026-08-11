//! Tests for the Provider trait and FnPlanner adapter (C10).

use code_from_docs::agent::{Agent, Decision, FnPlanner, Provider};
use code_from_docs::message::Conversation;
use code_from_docs::tool::Toolbox;
use code_from_docs::{harness, Outcome};

fn echo(_conv: &Conversation) -> Decision {
    Decision::Reply("echo".into())
}

// ── FnPlanner adapter ────────────────────────────────────────────────────────

#[test]
fn fn_planner_plan_delegates_to_wrapped_fn() {
    let p = FnPlanner(echo);
    let conv = Conversation::new();
    assert_eq!(p.plan(&conv), Decision::Reply("echo".into()));
}

// ── Generic Agent<P: Provider> ───────────────────────────────────────────────

#[test]
fn agent_with_fn_planner_runs_to_completion() {
    let agent = Agent::new("t", "sys", FnPlanner(echo));
    let tools = Toolbox::new();
    let run = harness::run(&agent, &tools, "go", 5);
    assert_eq!(run.outcome, Outcome::Replied("echo".into()));
    assert_eq!(run.steps, 1);
}

/// A custom struct-based provider — verifies the seam is open to any implementor.
struct ConstProvider(String);

impl Provider for ConstProvider {
    fn plan(&self, _conversation: &Conversation) -> Decision {
        Decision::Reply(self.0.clone())
    }
}

#[test]
fn agent_with_custom_provider_struct_runs() {
    let agent = Agent::new("t", "sys", ConstProvider("hello from struct".into()));
    let tools = Toolbox::new();
    let run = harness::run(&agent, &tools, "go", 5);
    assert_eq!(run.outcome, Outcome::Replied("hello from struct".into()));
}

// ── Blanket impl keeps existing fn-pointer usage intact ──────────────────────

#[test]
fn bare_fn_pointer_satisfies_provider_bound() {
    // Fn items coerce to fn pointers which satisfy the blanket impl —
    // no FnPlanner wrapper required.
    let agent: Agent<fn(&Conversation) -> Decision> = Agent::new("t", "sys", echo);
    let tools = Toolbox::new();
    let run = harness::run(&agent, &tools, "go", 5);
    assert_eq!(run.outcome, Outcome::Replied("echo".into()));
}
