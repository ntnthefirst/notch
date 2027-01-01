//! What the home page shows, and where.

choices! {
    /// Who chooses the widgets of the home page.
    Layout;
    /// The page itself, by what there is at the moment.
    Automatic => "automatic";
    /// The user: one widget for each place.
    Fixed => "fixed";
}

choices! {
    /// Something the home page can show in one of its places.
    Widget;
    /// What plays, with its controls.
    Music => "music";
    /// This week and what is next.
    Calendar => "calendar";
    /// The one thing that matters most at the moment.
    Now => "now";
    /// The time and the date.
    Clock => "clock";
    /// The focus session or the timer.
    Focus => "focus";
    /// The note on top, with what is still to do in it.
    Notes => "notes";
    /// What was copied last.
    Clipboard => "clipboard";
    /// The files that are kept.
    Tray => "tray";
    /// How full the battery is.
    Battery => "battery";
}

/// How many widgets stand side by side.
pub const PLACES: usize = 3;

section! {
    /// What the home page shows. The three places only count while the
    /// layout is fixed, and are kept while it is not.
    Home, "home";
    /// Who chooses the widgets.
    Layout => layout: Layout = Layout::Automatic;
    /// The widget of each place.
    Left => left: Widget = Widget::Music;
    Middle => middle: Widget = Widget::Calendar;
    Right => right: Widget = Widget::Now;
}

impl Home {
    /// The widgets from left to right, each only once. A file can name one
    /// twice: the first keeps it, and the other place gets the first
    /// widget that is free.
    pub fn places(&self) -> [Widget; PLACES] {
        let mut places = [self.left, self.middle, self.right];
        for at in 1..PLACES {
            let (before, rest) = places.split_at(at);
            if before.contains(&rest[0]) {
                let free = |widget: &&Widget| !places.contains(widget);
                places[at] = Widget::ALL.iter().find(free).copied().unwrap_or(rest[0]);
            }
        }
        places
    }

    /// Puts `widget` in the place `at`. When it stands in another place,
    /// the two change places, so no widget is there twice.
    pub fn put(&mut self, at: usize, widget: Widget) {
        let mut places = self.places();
        let Some(&old) = places.get(at) else {
            return;
        };
        if let Some(other) = places.iter().position(|&there| there == widget) {
            places[other] = old;
        }
        places[at] = widget;
        [self.left, self.middle, self.right] = places;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(left: Widget, middle: Widget, right: Widget) -> Home {
        Home {
            left,
            middle,
            right,
            ..Home::default()
        }
    }

    #[test]
    fn the_page_chooses_for_itself_until_the_user_does() {
        let home = Home::default();
        assert_eq!(home.layout, Layout::Automatic);
        assert_eq!(
            home.places(),
            [Widget::Music, Widget::Calendar, Widget::Now]
        );
    }

    #[test]
    fn a_widget_from_another_place_changes_places_with_what_is_there() {
        let mut home = Home::default();
        home.put(0, Widget::Now);
        assert_eq!(
            home.places(),
            [Widget::Now, Widget::Calendar, Widget::Music]
        );
        home.put(1, Widget::Notes);
        assert_eq!(home.places(), [Widget::Now, Widget::Notes, Widget::Music]);
        // Choosing what is there already changes nothing.
        let before = home.clone();
        home.put(2, Widget::Music);
        home.put(PLACES, Widget::Clock);
        assert_eq!(home, before);
    }

    #[test]
    fn a_file_that_names_a_widget_twice_still_gives_three_different_ones() {
        for widget in Widget::ALL {
            let places = of(*widget, *widget, *widget).places();
            assert_eq!(places[0], *widget);
            assert!(places[1] != places[0] && places[2] != places[0]);
            assert_ne!(places[1], places[2]);
        }
        let places = of(Widget::Music, Widget::Calendar, Widget::Music).places();
        assert_eq!(places, [Widget::Music, Widget::Calendar, Widget::Now]);
    }
}
