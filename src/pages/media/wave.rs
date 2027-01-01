//! The waveform: bars made of the sound that plays, and of nothing else.
//! In silence, while paused and before the first sound they lie at rest,
//! a quiet row of dots.

use super::super::context::Context;
use super::MEDIA;
use crate::geometry::Rect;
use crate::media::Session;
use crate::strings::Text;
use crate::theme::Color;
use crate::theme::media::{WAVE_BANDS_MAX, WAVE_EDGE_DIP};
use crate::theme::media_page::{
    WAVE_BANDS, WAVE_BAR, WAVE_GAP, WAVE_MAX, WAVE_MIN, WAVE_REST, WAVE_SPACE,
};
use crate::ui::{Id, Role, Ui};

pub(super) const WAVE: Id = MEDIA.child("waveform");

/// How many bars fit in `width`: as many on the left as on the right.
fn bars_in(width: f32) -> usize {
    let bars = ((width + WAVE_SPACE) / (WAVE_BAR + WAVE_SPACE)).floor();
    bars.max(0.0) as usize / 2 * 2
}

/// How loud `band` is, from 0 to 1.
fn level(levels: &[f32], band: usize) -> f32 {
    let level = levels.get(band).copied().unwrap_or(0.0);
    if level.is_nan() {
        0.0
    } else {
        level.clamp(0.0, 1.0)
    }
}

/// How high bar `bar` of `bars` stands, from 0 to 1. Low pitch is in the
/// middle and the high notes are at both ends. With more bars than there
/// are bands a bar between two bands stands between them.
fn height_of(levels: &[f32], bar: usize, bars: usize) -> f32 {
    let half = bars / 2;
    let from_middle = if bar < half {
        half - 1 - bar
    } else {
        bar - half
    };
    let last = levels.len().saturating_sub(1);
    let at = from_middle as f32 / half.saturating_sub(1).max(1) as f32 * last as f32;
    let (below, share) = (at.floor(), at.fract());
    let below = below as usize;
    level(levels, below) * (1.0 - share) + level(levels, (below + 1).min(last)) * share
}

/// Draws the bars in `room`, or nothing when large text left none.
pub(super) fn draw(ui: &mut Ui<'_>, room: Rect, cx: &Context<'_>, session: &Session) {
    let height = (room.height() - WAVE_GAP).min(WAVE_MAX);
    if height < WAVE_MIN {
        return;
    }
    let playing = session.is_playing();
    let name = if playing {
        Text::MediaNowPlaying
    } else {
        Text::TilePaused
    };
    // At the bottom of the room, right above the timeline.
    let area = Rect::new(room.left(), room.bottom() - height, room.width(), height);
    ui.record(WAVE, Role::Image, area).name(name.get(cx.lang));
    let heard = cx.models.waveform.filter(|_| playing).unwrap_or(&[]);
    let mut glided = [0.0_f32; WAVE_BANDS_MAX];
    let bands = heard.len().min(WAVE_BANDS_MAX);
    // Every band keeps its place while the sound is gone, so the bars come
    // down instead of vanishing.
    for (band, bar) in glided.iter_mut().enumerate().take(bands) {
        *bar = level(heard, band);
    }
    ui.glide(WAVE, &mut glided);
    let used = if bands == 0 { WAVE_BANDS } else { bands };
    let levels = &glided[..used.min(WAVE_BANDS_MAX)];
    let palette = ui.palette();
    let (rest, full) = (palette.text_tertiary, palette.text_secondary);
    let bars = bars_in(area.width());
    for bar in 0..bars {
        let from_middle = (bar as f32 + 0.5 - bars as f32 / 2.0).abs() / (bars as f32 / 2.0);
        let share = height_of(levels, bar, bars) * (1.0 - WAVE_EDGE_DIP * from_middle);
        let tall = WAVE_REST + share * (height - WAVE_REST);
        let left = area.left() + bar as f32 * (WAVE_BAR + WAVE_SPACE);
        let rect = Rect::new(left, area.center().y - tall / 2.0, WAVE_BAR, tall);
        let color: Color = rest.mix(full, share);
        ui.painter()
            .fill_rounded(ui.snap_rect(rect), WAVE_BAR.min(tall) / 2.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_mirror_the_sound_around_the_middle() {
        let levels = [1.0, 0.5, 0.0];
        let heights: Vec<f32> = (0..6).map(|bar| height_of(&levels, bar, 6)).collect();
        assert_eq!(heights, [0.0, 0.5, 1.0, 1.0, 0.5, 0.0]);
        // With more bars every band is still there.
        let heights: Vec<f32> = (0..10).map(|bar| height_of(&levels, bar, 10)).collect();
        assert_eq!(heights[4..7], [1.0, 1.0, 0.75]);
        assert_eq!(heights[9], 0.0);
    }

    #[test]
    fn silence_and_nonsense_lie_still() {
        for levels in [&[][..], &[0.0; 28], &[f32::NAN, -3.0]] {
            for bar in 0..56 {
                assert_eq!(height_of(levels, bar, 56), 0.0);
            }
        }
        assert_eq!(height_of(&[9.0], 0, 2), 1.0);
        assert_eq!(bars_in(0.0), 0);
        assert_eq!(bars_in(336.0), 56);
    }
}
