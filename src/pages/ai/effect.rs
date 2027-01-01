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
    /// Link it anew, to the address and the key in use now.
    Relink(Tool),
    /// Let tools connect to the address, or stop that.
    Connect(bool),
    /// Every tool that has the old key is shut out.
    NewKey,
}
