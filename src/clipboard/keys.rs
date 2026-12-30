//! The keys of a paste.
//!
//! Pasting into another program means pressing Ctrl+V for the user. Which
//! keys that takes depends on what the user is still holding: Shift for a
//! plain paste, or the keys of the shortcut that opened the page. Those
//! would turn Ctrl+V into another shortcut, so they are let go first.
//!
//! The plan is data. Sending it belongs to the Windows side, and happens
//! only in answer to a click or key press of the user on an item.

/// A key that changes what other keys mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    LeftControl,
    RightControl,
    LeftShift,
    RightShift,
    LeftAlt,
    RightAlt,
    LeftWin,
    RightWin,
}

impl Modifier {
    pub const ALL: [Self; 8] = [
        Self::LeftControl,
        Self::RightControl,
        Self::LeftShift,
        Self::RightShift,
        Self::LeftAlt,
        Self::RightAlt,
        Self::LeftWin,
        Self::RightWin,
    ];

    pub const fn is_control(self) -> bool {
        matches!(self, Self::LeftControl | Self::RightControl)
    }

    /// Whether the key is one of those a keyboard reports with an extra
    /// mark, which Windows wants to be told when the key is sent.
    pub const fn is_extended(self) -> bool {
        matches!(
            self,
            Self::RightControl | Self::RightAlt | Self::LeftWin | Self::RightWin
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Modifier(Modifier),
    V,
}

/// One key going down or coming up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stroke {
    pub key: Key,
    pub down: bool,
}

impl Stroke {
    const fn down(key: Key) -> Self {
        Self { key, down: true }
    }

    const fn up(key: Key) -> Self {
        Self { key, down: false }
    }
}

/// The strokes that make the window with the keyboard see Ctrl+V and
/// nothing else, given the modifiers that are down now.
///
/// Modifiers that are let go are not pressed again afterwards. The user
/// may have released them in the meantime, and a key that is pressed for
/// them and never released would stay stuck.
pub fn paste_chord(held: &[Modifier]) -> Vec<Stroke> {
    let control_held = held.iter().any(|modifier| modifier.is_control());
    let control = Key::Modifier(Modifier::LeftControl);
    let mut strokes = Vec::new();
    // Control goes down before the others come up: with it down, letting
    // go of Alt does not open a menu and letting go of the Windows key
    // does not open Start.
    if !control_held {
        strokes.push(Stroke::down(control));
    }
    let in_the_way = Modifier::ALL
        .into_iter()
        .filter(|modifier| !modifier.is_control() && held.contains(modifier));
    strokes.extend(in_the_way.map(|modifier| Stroke::up(Key::Modifier(modifier))));
    strokes.push(Stroke::down(Key::V));
    strokes.push(Stroke::up(Key::V));
    // A Control the user holds is theirs to release.
    if !control_held {
        strokes.push(Stroke::up(control));
    }
    strokes
}

/// The strokes that let go of every key `strokes` pressed, last pressed
/// first. For when sending was cut short: a key that went down and never
/// came up would stay stuck, and letting go of a key that is up does
/// nothing.
pub fn let_go(strokes: &[Stroke]) -> Vec<Stroke> {
    let pressed = strokes.iter().rev().filter(|stroke| stroke.down);
    pressed.map(|stroke| Stroke::up(stroke.key)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL: Key = Key::Modifier(Modifier::LeftControl);

    fn up(modifier: Modifier) -> Stroke {
        Stroke::up(Key::Modifier(modifier))
    }

    /// Every set of modifiers that can be down.
    fn every_hold() -> impl Iterator<Item = Vec<Modifier>> {
        (0..1_u32 << Modifier::ALL.len()).map(|bits| {
            Modifier::ALL
                .into_iter()
                .enumerate()
                .filter(|(at, _)| bits & (1 << at) != 0)
                .map(|(_, modifier)| modifier)
                .collect()
        })
    }

    #[test]
    fn with_nothing_held_it_is_plain_control_v() {
        assert_eq!(
            paste_chord(&[]),
            [
                Stroke::down(CONTROL),
                Stroke::down(Key::V),
                Stroke::up(Key::V),
                Stroke::up(CONTROL),
            ]
        );
    }

    #[test]
    fn shift_for_a_plain_paste_is_let_go_under_control() {
        assert_eq!(
            paste_chord(&[Modifier::RightShift]),
            [
                Stroke::down(CONTROL),
                up(Modifier::RightShift),
                Stroke::down(Key::V),
                Stroke::up(Key::V),
                Stroke::up(CONTROL),
            ]
        );
    }

    #[test]
    fn the_shortcut_that_opened_the_page_does_not_come_back() {
        // Ctrl+Alt still down: Ctrl+Alt+V would open the page again.
        let held = [Modifier::LeftAlt, Modifier::LeftControl];
        assert_eq!(
            paste_chord(&held),
            [
                up(Modifier::LeftAlt),
                Stroke::down(Key::V),
                Stroke::up(Key::V)
            ]
        );
    }

    #[test]
    fn alt_gr_is_control_with_the_right_alt() {
        // Windows reports AltGr as left Control and right Alt together.
        let held = [Modifier::LeftControl, Modifier::RightAlt];
        assert_eq!(
            paste_chord(&held),
            [
                up(Modifier::RightAlt),
                Stroke::down(Key::V),
                Stroke::up(Key::V)
            ]
        );
    }

    #[test]
    fn a_modifier_named_twice_is_let_go_once() {
        let held = [Modifier::LeftWin, Modifier::LeftWin];
        let strokes = paste_chord(&held);
        let let_go = strokes.iter().filter(|s| **s == up(Modifier::LeftWin));
        assert_eq!(let_go.count(), 1);
    }

    #[test]
    fn whatever_is_held_the_window_sees_control_v_and_nothing_else() {
        for held in every_hold() {
            let mut down: Vec<Key> = held.iter().map(|m| Key::Modifier(*m)).collect();
            let mut pressed_v = 0;
            for stroke in paste_chord(&held) {
                if stroke.down {
                    assert!(!down.contains(&stroke.key), "{held:?}: pressed twice");
                    down.push(stroke.key);
                } else {
                    assert!(down.contains(&stroke.key), "{held:?}: let go unheld");
                    down.retain(|key| *key != stroke.key);
                }
                if stroke == Stroke::down(Key::V) {
                    pressed_v += 1;
                    let others = down.iter().filter(|key| **key != Key::V);
                    let all_control = others
                        .clone()
                        .all(|key| matches!(key, Key::Modifier(modifier) if modifier.is_control()));
                    assert!(all_control, "{held:?}: V under {down:?}");
                    assert!(others.count() >= 1, "{held:?}: V without Control");
                }
            }
            assert_eq!(pressed_v, 1, "{held:?}");
            // Nothing is left down that the user was not holding, and V
            // is up again.
            let left_down_by_us = down
                .iter()
                .any(|key| !matches!(key, Key::Modifier(modifier) if held.contains(modifier)));
            assert!(!left_down_by_us, "{held:?}: left down {down:?}");
        }
    }

    #[test]
    fn letting_go_names_every_key_that_was_pressed_and_no_other() {
        assert_eq!(
            let_go(&paste_chord(&[Modifier::LeftShift])),
            [Stroke::up(Key::V), Stroke::up(CONTROL)]
        );
        let held = [Modifier::RightControl, Modifier::LeftWin];
        assert_eq!(let_go(&paste_chord(&held)), [Stroke::up(Key::V)]);
        assert!(let_go(&[]).is_empty());
    }

    #[test]
    fn the_right_hand_and_windows_keys_carry_the_extra_mark() {
        let extended: Vec<Modifier> = Modifier::ALL
            .into_iter()
            .filter(|modifier| modifier.is_extended())
            .collect();
        assert_eq!(
            extended,
            [
                Modifier::RightControl,
                Modifier::RightAlt,
                Modifier::LeftWin,
                Modifier::RightWin
            ]
        );
    }

    #[test]
    fn only_control_is_ever_pressed_for_the_user() {
        for held in every_hold() {
            for stroke in paste_chord(&held) {
                if stroke.down {
                    assert!(matches!(stroke.key, CONTROL | Key::V), "{held:?}");
                }
            }
        }
    }
}
