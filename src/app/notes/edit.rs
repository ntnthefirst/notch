//! What was typed, carried out on a note. The checklist has rules of its
//! own for a few keys; everything else is what any text field does.

use crate::notes::model::Note;
use crate::pages::notes::FIELD;
use crate::pages::{Effect, Host, TextEdit, Typing};
use crate::ui::Key;

pub(super) fn carry_out(
    note: &mut Note,
    edit: TextEdit,
    host: &mut Host,
    now_ms: u64,
) -> Vec<Effect> {
    match &edit {
        TextEdit::Key(stroke) if stroke.key == Key::Enter && !stroke.ctrl => {
            note.press_enter(now_ms);
        }
        TextEdit::Key(stroke) if stroke.key == Key::Backspace && !stroke.ctrl => {
            note.press_backspace(now_ms);
        }
        TextEdit::Text(Typing::Char(typed)) if !typed.is_control() => {
            note.type_text(now_ms, typed.encode_utf8(&mut [0; 4]));
        }
        _ => return note.edit(now_ms, |editor| host.edit_text(FIELD, editor, edit)),
    }
    Vec::new()
}
