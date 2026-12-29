//! The widgets that come with the app.
//!
//! Each is a widget file like any other and is held to the same validator.
//! None is installed on its own. The user picks one, and for the ones that
//! fetch data that choice, with the place or the repository filled in, is
//! what allows the request.

use crate::json::{self, Value};
use crate::storage::DataDir;
use crate::strings::Lang;

use super::model::Widget;
use super::parse::unknown_param;
use super::store::{self, StoreError};

/// The field of a widget file that holds its parameters.
const PARAMS: &str = "params";
/// The field that points an editor at the schema. The path in a shipped
/// file is relative to this repository, so it is left out of a copy.
const SCHEMA: &str = "$schema";

/// A widget file that is built into the app.
#[derive(Clone, Copy, Debug)]
pub struct Shipped {
    pub id: &'static str,
    pub json: &'static str,
    /// Whether the widget asks a server for data once it is enabled.
    pub network: bool,
}

pub const ALL: [Shipped; 5] = [
    Shipped {
        id: "weather",
        json: include_str!("../../assets/widgets/weather.json"),
        network: true,
    },
    Shipped {
        id: "countdown",
        json: include_str!("../../assets/widgets/countdown.json"),
        network: false,
    },
    Shipped {
        id: "checklist",
        json: include_str!("../../assets/widgets/checklist.json"),
        network: false,
    },
    Shipped {
        id: "github-stars",
        json: include_str!("../../assets/widgets/github-stars.json"),
        network: true,
    },
    Shipped {
        id: "system-health",
        json: include_str!("../../assets/widgets/system-health.json"),
        network: false,
    },
];

pub fn find(id: &str) -> Option<&'static Shipped> {
    ALL.iter().find(|shipped| shipped.id == id)
}

impl Shipped {
    /// The parameters this widget takes, with the values it ships with.
    pub fn params(&self) -> Vec<(String, String)> {
        let Ok(value) = json::parse(self.json) else {
            return Vec::new();
        };
        let Some(params) = value.get(PARAMS).and_then(Value::as_object) else {
            return Vec::new();
        };
        params
            .iter()
            .filter_map(|(name, value)| Some((name.to_owned(), value.as_str()?.to_owned())))
            .collect()
    }

    /// The widget file with these values for its parameters. The others
    /// keep the value they ship with. Fails with the name of a parameter
    /// this widget does not have.
    pub fn with_params<'a>(&self, params: &[(&'a str, &str)]) -> Result<String, &'a str> {
        let mut value = json::parse(self.json).unwrap_or(Value::Null);
        let Some(root) = value.as_object_mut() else {
            return Ok(self.json.to_owned());
        };
        root.remove(SCHEMA);
        for (name, text) in params {
            let known = root.get_mut(PARAMS).and_then(Value::as_object_mut);
            match known {
                Some(known) if known.contains_key(name) => known.insert(*name, *text),
                _ => return Err(name),
            };
        }
        Ok(json::to_pretty(&value))
    }
}

/// Saves the shipped widget `id` with these parameters, so it shows up
/// like any widget the user made. The result goes through the validator,
/// so a parameter cannot smuggle in anything a hand-written file could
/// not.
pub fn enable(
    dir: &DataDir,
    id: &str,
    params: &[(&str, &str)],
    lang: Lang,
) -> Result<Widget, StoreError> {
    let shipped = find(id).ok_or(StoreError::NotFound)?;
    let text = shipped
        .with_params(params)
        .map_err(|name| StoreError::Invalid(unknown_param(name)))?;
    store::set(dir, &text, lang)
}

#[cfg(test)]
mod tests;
