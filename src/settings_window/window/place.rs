//! Where the window stood when it was last closed.

use crate::json::{self, Object, Value};
use crate::platform::app_window::Placement;
use crate::platform::display::Monitor;
use crate::platform::px::PxRect;
use crate::storage::DataDir;
use crate::theme::settings_window::DEFAULT_SIZE;

const FILE: &str = "settings-window.json";
const BASE_DPI: f32 = 96.0;

/// The saved place, if there is one that makes sense.
pub(super) fn load(data: &DataDir) -> Option<Placement> {
    let bytes = data.read(FILE).ok()??;
    let text = std::str::from_utf8(&bytes).ok()?;
    let value = json::parse(text).ok()?;
    let number = |key: &str| {
        let found = value.get(key)?.as_f64()?;
        (found.abs() < 100_000.0).then_some(found as i32)
    };
    let rect = PxRect::new(
        number("left")?,
        number("top")?,
        number("right")?,
        number("bottom")?,
    );
    (rect.width() > 0 && rect.height() > 0).then_some(Placement {
        rect,
        maximized: value.get("maximized").and_then(Value::as_bool) == Some(true),
    })
}

/// Saves the place. A failure costs nothing but the next opening place.
pub(super) fn save(data: &DataDir, place: Placement) {
    let mut object = Object::new();
    for (key, number) in [
        ("left", place.rect.left),
        ("top", place.rect.top),
        ("right", place.rect.right),
        ("bottom", place.rect.bottom),
    ] {
        object.insert(key, Value::from(i64::from(number)));
    }
    object.insert("maximized", Value::from(place.maximized));
    let text = Value::Object(object).to_string();
    let _ = data.write(FILE, text.as_bytes());
}

/// The usual size in the middle of the screen, for the first time.
pub(super) fn centred(monitor: Monitor) -> PxRect {
    let scale = monitor.dpi as f32 / BASE_DPI;
    let work = monitor.work;
    let width = ((DEFAULT_SIZE.width * scale) as i32).min(work.width());
    let height = ((DEFAULT_SIZE.height * scale) as i32).min(work.height());
    let left = work.left + (work.width() - width) / 2;
    let top = work.top + (work.height() - height) / 2;
    PxRect::new(left, top, left + width, top + height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::testing::TestDir;

    #[test]
    fn the_place_is_remembered_and_nonsense_is_not() {
        let folder = TestDir::new("settings-place");
        let data = DataDir::new(folder.path().join("data"));
        assert_eq!(load(&data), None);
        let place = Placement {
            rect: PxRect::new(-1200, 40, -300, 700),
            maximized: true,
        };
        save(&data, place);
        assert_eq!(load(&data), Some(place));
        data.write(FILE, b"{\"left\": 5}").unwrap();
        assert_eq!(load(&data), None);
    }

    #[test]
    fn a_new_window_stands_in_the_middle_and_fits() {
        let work = PxRect::new(0, 0, 800, 560);
        let monitor = Monitor {
            bounds: work,
            work,
            dpi: 96,
        };
        assert_eq!(centred(monitor), PxRect::new(0, 0, 800, 560));
    }
}
