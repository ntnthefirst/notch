//! Shorthand for the validator's tests.

use super::{Problem, Reason, widget_text};
use crate::strings::Lang;
use crate::widgets::model::Widget;

pub(in crate::widgets) fn read(text: &str) -> Result<Widget, Problem> {
    widget_text(text, Lang::En)
}

/// Where and why `text` is turned down. Panics when it is not.
pub(in crate::widgets) fn problem(text: &str) -> (String, Reason) {
    let problem = read(text).expect_err("the widget should be refused");
    (problem.path, problem.reason)
}

/// A valid widget with these fields added at the top. It brings a title
/// unless `fields` has one.
pub(in crate::widgets) fn with(fields: &str) -> String {
    let title = if fields.contains(r#""title""#) {
        ""
    } else {
        r#""title":"T","#
    };
    format!(r#"{{"id":"w",{title}"elements":[{{"type":"text","text":"x"}}],{fields}}}"#)
}

/// A valid widget that holds this one element and has data to show.
pub(in crate::widgets) fn element(element: &str) -> String {
    format!(r#"{{"id":"w","title":"T","source":{{"type":"system"}},"elements":[{element}]}}"#)
}
