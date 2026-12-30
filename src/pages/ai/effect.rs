//! What only the AI page asks for.

use crate::ai::Tool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiEffect {
    /// The user picked the answer at `option` of this question.
    Answer {
        question: u64,
        option: usize,
    },
    /// The user closed a question without answering. That is no answer.
    DismissQuestion(u64),
    DismissNotice(u64),
    /// The user saw what linking changes and asked for it.
    Link(Tool),
    Unlink(Tool),
}
