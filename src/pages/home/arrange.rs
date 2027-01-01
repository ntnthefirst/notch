//! Finds the room for the widgets of the home page: side by side over
//! the whole width, each as wide as suits it.

use crate::settings::home::Widget;
use crate::theme::home::{BETWEEN, FIGURE, LIST, MUSIC, TIME, WEEK, Width};
use crate::theme::kit::GRID;

/// A widget and its place, from the left edge of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    pub(super) widget: Widget,
    pub(super) left: f32,
    pub(super) width: f32,
}

impl Spot {
    pub(super) fn right(&self) -> f32 {
        self.left + self.width
    }
}

const fn width_of(widget: Widget) -> Width {
    match widget {
        Widget::Music => MUSIC,
        Widget::Calendar => WEEK,
        Widget::Clock => TIME,
        Widget::Now | Widget::Focus | Widget::Battery => FIGURE,
        Widget::Notes | Widget::Clipboard | Widget::Tray => LIST,
    }
}

/// Places `widgets` next to each other in `room`. Each gets the width it
/// likes and an equal share of what is left; when there is too little,
/// those who can spare most give most.
pub(super) fn arrange(room: f32, widgets: &[Widget]) -> Vec<Spot> {
    let gaps = BETWEEN * widgets.len().saturating_sub(1) as f32;
    let room = (room - gaps).max(0.0);
    let widths: Vec<Width> = widgets.iter().map(|widget| width_of(*widget)).collect();
    let liked: f32 = widths.iter().map(|width| width.liked).sum();
    let spare: f32 = widths.iter().map(|width| width.liked - width.least).sum();
    let over = room - liked;
    let given = |width: &Width| {
        if over >= 0.0 {
            width.liked + over / widths.len() as f32
        } else {
            width.liked + over * (width.liked - width.least) / spare.max(1.0)
        }
    };
    let on_grid = |width: f32| ((width / GRID).floor() * GRID).max(0.0);
    let mut given: Vec<f32> = widths.iter().map(|width| on_grid(given(width))).collect();
    // What the grid leaves over goes to the widest.
    let left_over = room - given.iter().sum::<f32>();
    let widest = (0..given.len()).max_by(|a, b| given[*a].total_cmp(&given[*b]));
    if let Some(at) = widest {
        given[at] += left_over;
    }
    let mut left = 0.0;
    let spots = widgets.iter().zip(given).map(|(widget, width)| {
        let spot = Spot {
            widget: *widget,
            left,
            width,
        };
        left += width + BETWEEN;
        spot
    });
    spots.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::pages::PAGE_WIDTH;

    #[test]
    fn any_three_widgets_fill_the_page_and_have_the_room_they_need() {
        for first in Widget::ALL {
            for second in Widget::ALL {
                for third in Widget::ALL {
                    let widgets = [*first, *second, *third];
                    if first == second || second == third || first == third {
                        continue;
                    }
                    for count in 1..=3 {
                        fills(&widgets[..count]);
                    }
                }
            }
        }
    }

    fn fills(widgets: &[Widget]) {
        let spots = arrange(PAGE_WIDTH, widgets);
        assert_eq!(spots[0].left, 0.0);
        let end = spots.last().map(Spot::right);
        assert_eq!(end, Some(PAGE_WIDTH), "{spots:?}");
        for (spot, widget) in spots.iter().zip(widgets) {
            assert_eq!(spot.widget, *widget);
            assert!(spot.width >= width_of(*widget).least, "{spots:?}");
            assert_eq!(spot.width % GRID, 0.0, "{spots:?}");
        }
        for pair in spots.windows(2) {
            assert_eq!(pair[1].left - pair[0].right(), BETWEEN);
        }
    }

    #[test]
    fn two_widgets_share_what_a_third_would_have() {
        let three = arrange(PAGE_WIDTH, &[Widget::Music, Widget::Calendar, Widget::Now]);
        let two = arrange(PAGE_WIDTH, &[Widget::Music, Widget::Calendar]);
        assert!(two[0].width > three[0].width && two[1].width > three[1].width);
    }

    #[test]
    fn a_page_without_room_breaks_nothing() {
        assert!(arrange(PAGE_WIDTH, &[]).is_empty());
        let spots = arrange(10.0, &[Widget::Music, Widget::Clock]);
        assert!(spots.iter().all(|spot| spot.width >= 0.0));
    }
}
