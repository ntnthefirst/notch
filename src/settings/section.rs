//! What a settings section is made of.
//!
//! A section is a group of settings under one key of the settings file. The
//! `section!` macro writes one from a list of fields: the struct, its
//! defaults, how it is read and written, and which fields differ between
//! two versions of it. Each field is stored under its own name.

use crate::json::{Object, Value};

/// A value that a setting can hold and the settings file can store.
pub trait Stored: Sized {
    /// Reads the value. Gives nothing for the wrong type or for a value the
    /// setting does not allow; the setting then keeps its default.
    fn from_json(value: &Value) -> Option<Self>;

    fn to_json(&self) -> Value;
}

impl Stored for bool {
    fn from_json(value: &Value) -> Option<Self> {
        value.as_bool()
    }

    fn to_json(&self) -> Value {
        Value::from(*self)
    }
}

/// A group of settings under one key of the settings file.
pub trait Section: Default {
    /// The key of the section in the settings file.
    const KEY: &'static str;

    /// Names one setting of the section.
    type Field: Copy;

    /// Reads the section from its object in the file. A field that is
    /// missing or cannot be used falls back to its default on its own; the
    /// other fields are not affected.
    fn read(raw: &Object) -> Self;

    /// Writes every field into the section's object, leaving any other key
    /// in it alone.
    fn write(&self, raw: &mut Object);

    /// The fields whose value differs in `new`.
    fn changed(&self, new: &Self) -> Vec<Self::Field>;
}

/// Reads a section out of the whole settings file.
pub(super) fn read_from<S: Section>(file: &Object) -> S {
    file.get(S::KEY)
        .and_then(Value::as_object)
        .map(S::read)
        .unwrap_or_default()
}

/// Writes a section into the whole settings file.
pub(super) fn write_into<S: Section>(section: &S, file: &mut Object) {
    let empty = || Value::Object(Object::new());
    let (slot, _) = file.get_or_insert_with(S::KEY, empty);
    if slot.as_object().is_none() {
        // Something that is not a section sits under the section's key.
        *slot = empty();
    }
    if let Some(raw) = slot.as_object_mut() {
        section.write(raw);
    }
}

/// Declares a settings section: its name and key, then one line per field
/// with the name used for it in [`Section::Field`], its type and default.
macro_rules! section {
    (
        $(#[$doc:meta])*
        $name:ident, $key:literal;
        $($(#[$field_doc:meta])* $variant:ident => $field:ident: $kind:ty = $default:expr;)+
    ) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name {
            $($(#[$field_doc])* pub $field: $kind,)+
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)+ }
            }
        }

        /// One setting of this section.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Field {
            $($(#[$field_doc])* $variant,)+
        }

        impl $crate::settings::section::Section for $name {
            const KEY: &'static str = $key;

            type Field = Field;

            fn read(raw: &$crate::json::Object) -> Self {
                use $crate::settings::section::Stored;
                let defaults = Self::default();
                Self {
                    $($field: raw
                        .get(stringify!($field))
                        .and_then(<$kind>::from_json)
                        .unwrap_or(defaults.$field),)+
                }
            }

            fn write(&self, raw: &mut $crate::json::Object) {
                use $crate::settings::section::Stored;
                $(raw.insert(stringify!($field), self.$field.to_json());)+
            }

            fn changed(&self, new: &Self) -> Vec<Field> {
                let mut fields = Vec::new();
                $(if self.$field != new.$field {
                    fields.push(Field::$variant);
                })+
                fields
            }
        }
    };
}

/// Declares a setting with a fixed list of choices, each with the word that
/// stands for it in the settings file.
macro_rules! choices {
    (
        $(#[$doc:meta])*
        $name:ident;
        $($(#[$choice_doc:meta])* $variant:ident => $code:literal;)+
    ) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$choice_doc])* $variant,)+
        }

        impl $name {
            /// Every choice, in the order the settings show them.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// The word for this choice in the settings file.
            pub const fn code(self) -> &'static str {
                match self {
                    $(Self::$variant => $code,)+
                }
            }

            /// The choice a word from the settings file stands for.
            pub fn from_code(code: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|choice| choice.code() == code)
            }
        }

        impl $crate::settings::section::Stored for $name {
            fn from_json(value: &$crate::json::Value) -> Option<Self> {
                value.as_str().and_then(Self::from_code)
            }

            fn to_json(&self) -> $crate::json::Value {
                $crate::json::Value::from(self.code())
            }
        }
    };
}
