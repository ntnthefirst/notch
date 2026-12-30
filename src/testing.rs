//! What the tests of more than one feature need.

pub mod sources;

/// A small generator of numbers that look random and are the same on
/// every run, so a session that failed once fails again from its seed.
pub struct Dice(pub u64);

impl Dice {
    /// A number below `sides`.
    pub fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % sides
    }

    /// One of `from`.
    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len())]
    }
}

/// Repeatable bytes that cover every value.
pub fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    (0..len)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

#[test]
fn the_same_seed_rolls_the_same_session() {
    let session = |seed| {
        let mut dice = Dice(seed);
        (0..200).map(|_| dice.roll(1_000)).collect::<Vec<_>>()
    };
    assert_eq!(session(7), session(7));
    assert_ne!(session(7), session(8));
}

#[test]
fn a_roll_stays_below_its_sides_and_reaches_all_of_them() {
    let mut dice = Dice(2027);
    let mut seen = [false; 6];
    for _ in 0..600 {
        seen[dice.roll(6)] = true;
    }
    assert_eq!(seen, [true; 6]);
    assert_eq!(dice.roll(1), 0);
    assert!((0..600).all(|_| [3, 5, 8].contains(&dice.pick(&[3, 5, 8]))));
}

#[test]
fn noise_is_repeatable_and_covers_every_value() {
    let bytes = noise(64 * 1024, 3);
    assert_eq!(bytes, noise(64 * 1024, 3));
    assert_ne!(bytes, noise(64 * 1024, 4));
    assert!((0..=255_u8).all(|value| bytes.contains(&value)));
    assert_eq!(noise(0, 3), b"");
}
