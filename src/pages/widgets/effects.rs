//! What the widgets page asks the app to do.

use std::fmt;

use crate::widgets::model::WidgetId;

/// A wish of the widgets page. A link is opened with the shared
/// [`Effect::OpenLink`](crate::pages::Effect::OpenLink).
#[derive(Clone, Debug, PartialEq)]
pub enum WidgetsEffect {
    /// Tell whoever made the widget that its button was pressed.
    Report { widget: WidgetId, action: String },
    /// Tick an item of a checklist, or clear its tick.
    Tick { widget: WidgetId, check: String },
    /// Add a widget that comes with the app, with these parameters. The
    /// user chose it, which is what allows its requests.
    Add {
        shipped: &'static str,
        values: Values,
    },
    /// Take a widget that comes with the app out of the folder. Its file
    /// goes to the trash, never deleted.
    Remove(&'static str),
    /// The same for any file in the widgets folder, by the name it shows.
    Discard(String),
}

/// The parameters the user filled in.
#[derive(Clone, PartialEq, Eq)]
pub struct Values(pub Vec<(String, String)>);

/// Leaves the values out: the user wrote them.
impl fmt::Debug for Values {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Values(..)")
    }
}
