use super::*;

const PLACE: Rect = Rect::new(10.0, 20.0, 50.0, 50.0);
const WIDE: Size = Size::new(200.0, 100.0);
const TALL: Size = Size::new(100.0, 400.0);

#[test]
fn a_picture_that_covers_loses_what_sticks_out_on_both_sides() {
    let (part, place) = placement(WIDE, PLACE, Scaling::Cover);
    assert_eq!(part, Rect::new(50.0, 0.0, 100.0, 100.0));
    assert_eq!(place, PLACE);
    let (part, place) = placement(TALL, PLACE, Scaling::Cover);
    assert_eq!(part, Rect::new(0.0, 150.0, 100.0, 100.0));
    assert_eq!(place, PLACE);
}

#[test]
fn a_picture_that_is_contained_shows_whole_in_the_middle() {
    let (part, place) = placement(WIDE, PLACE, Scaling::Contain);
    assert_eq!(part, Rect::new(0.0, 0.0, 200.0, 100.0));
    assert_eq!(place, Rect::new(10.0, 32.5, 50.0, 25.0));
    let (part, place) = placement(TALL, PLACE, Scaling::Contain);
    assert_eq!(part, Rect::new(0.0, 0.0, 100.0, 400.0));
    assert_eq!(place, Rect::new(28.75, 20.0, 12.5, 50.0));
}

#[test]
fn a_picture_shaped_like_its_place_is_shown_as_it_is() {
    let square = Size::new(64.0, 64.0);
    for scaling in [Scaling::Cover, Scaling::Contain] {
        let (part, place) = placement(square, PLACE, scaling);
        assert_eq!(part, Rect::new(0.0, 0.0, 64.0, 64.0));
        assert_eq!(place, PLACE);
    }
}

#[test]
fn the_icon_that_stands_in_takes_at_most_half_of_a_place() {
    assert_eq!(fallback_side(40.0), 20.0);
    assert_eq!(fallback_side(48.0), 24.0);
    assert_eq!(fallback_side(64.0), 32.0);
    assert_eq!(fallback_side(400.0), 32.0);
    // Never smaller than the smallest icon there is.
    assert_eq!(fallback_side(24.0), 16.0);
}

#[test]
fn an_image_fills_its_place_with_small_corners_unless_told_otherwise() {
    let image = Image::new("Hoes", Picture::Loading);
    assert_eq!(image.scaling, Scaling::Cover);
    assert_eq!(image.radius, RADIUS_SMALL);
    assert_eq!(image.fallback, None);
    let icon = Image::new("Bestand", Picture::Missing)
        .contain()
        .radius(0.0)
        .fallback(Icon::File);
    assert_eq!(icon.scaling, Scaling::Contain);
    assert_eq!((icon.radius, icon.fallback), (0.0, Some(Icon::File)));
}
