use super::*;
use crate::calendar::testing::{event, utc};

/// Links that lead to a meeting, with the service and the link as it is
/// handed on.
const MEETINGS: &[(&str, Service, &str)] = &[
    (
        "https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc%40thread.v2/0?context=%7b%22Tid%22%3a%221%22%7d",
        Service::Teams,
        "https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc%40thread.v2/0?context=%7b%22Tid%22%3a%221%22%7d",
    ),
    // An `@` after the host is part of the path, not a user name.
    (
        "https://teams.microsoft.com/l/meetup-join/19:meeting_abc@thread.v2/0",
        Service::Teams,
        "https://teams.microsoft.com/l/meetup-join/19:meeting_abc@thread.v2/0",
    ),
    (
        "https://teams.microsoft.com/meet/2468013579?p=AbCdEf",
        Service::Teams,
        "https://teams.microsoft.com/meet/2468013579?p=AbCdEf",
    ),
    (
        "https://teams.live.com/meet/9876543210",
        Service::Teams,
        "https://teams.live.com/meet/9876543210",
    ),
    (
        "https://zoom.us/j/1234567890?pwd=abc",
        Service::Zoom,
        "https://zoom.us/j/1234567890?pwd=abc",
    ),
    (
        "https://us02web.zoom.us/j/1234567890",
        Service::Zoom,
        "https://us02web.zoom.us/j/1234567890",
    ),
    (
        "https://company.zoom.us/my/sam",
        Service::Zoom,
        "https://company.zoom.us/my/sam",
    ),
    (
        "https://zoom.us/wc/join/1234567890",
        Service::Zoom,
        "https://zoom.us/wc/join/1234567890",
    ),
    (
        "https://agency.zoomgov.com/j/1601234567",
        Service::Zoom,
        "https://agency.zoomgov.com/j/1601234567",
    ),
    (
        "https://meet.google.com/abc-defg-hij",
        Service::Meet,
        "https://meet.google.com/abc-defg-hij",
    ),
    (
        "https://meet.google.com/abc-defg-hij?authuser=0",
        Service::Meet,
        "https://meet.google.com/abc-defg-hij?authuser=0",
    ),
    (
        "https://meet.google.com/lookup/team-sync",
        Service::Meet,
        "https://meet.google.com/lookup/team-sync",
    ),
    (
        "https://company.webex.com/meet/sam",
        Service::Webex,
        "https://company.webex.com/meet/sam",
    ),
    (
        "https://company.webex.com/company/j.php?MTID=m0123456789abcdef",
        Service::Webex,
        "https://company.webex.com/company/j.php?MTID=m0123456789abcdef",
    ),
    (
        "https://meet.jit.si/TeamOverleg",
        Service::Jitsi,
        "https://meet.jit.si/TeamOverleg",
    ),
    (
        "https://whereby.com/sam-room",
        Service::Whereby,
        "https://whereby.com/sam-room",
    ),
    (
        "https://company.whereby.com/standup",
        Service::Whereby,
        "https://company.whereby.com/standup",
    ),
    // The scheme and the host are read in any case and handed on in small
    // letters; the rest is left as it is.
    (
        "HTTPS://Meet.Google.com/abc-defg-hij",
        Service::Meet,
        "https://meet.google.com/abc-defg-hij",
    ),
    (
        "https://ZOOM.us/j/123?pwd=AbC",
        Service::Zoom,
        "https://zoom.us/j/123?pwd=AbC",
    ),
];

#[test]
fn links_to_meetings_are_found_with_their_service() {
    for (text, service, link) in MEETINGS {
        let found = find_in(text).unwrap_or_else(|| panic!("a meeting in {text}"));
        assert_eq!(found.service(), *service, "{text}");
        assert_eq!(found.as_str(), *link, "{text}");
    }
}

/// Texts without a meeting link in them.
const NOT_MEETINGS: &[&str] = &[
    "",
    "Zoom",
    "zoom.us/j/1234567890",
    "http://zoom.us/j/1234567890",
    "ftp://zoom.us/j/1234567890",
    // Not the host of a service, however much it looks like one.
    "https://zoom.us.evil.example/j/1234567890",
    "https://evilzoom.us/j/1234567890",
    "https://notmeet.google.com/abc-defg-hij",
    "https://meet.google.com.evil.example/abc-defg-hij",
    "https://evil.example/zoom.us/j/1234567890",
    "https://evil.example/?next=https%3A%2F%2Fzoom.us%2Fj%2F1",
    "https://teams.microsoft.com.evil.example/l/meetup-join/1/0",
    "https://xn--zom-0na.us/j/1234567890",
    "https://zoom.us./j/1234567890",
    // A link inside another link goes where the outer one sends it.
    "https://evil.example/https://zoom.us/j/1234567890",
    "https://example.com/url?q=https://zoom.us/j/1234567890&sa=D",
    "https://https://meet.google.com/abc-defg-hij",
    // A user name, a port or a backslash hides where a link goes.
    "https://zoom.us@evil.example/j/1234567890",
    "https://evil.example@zoom.us/j/1234567890",
    "https://zoom.us:8443/j/1234567890",
    "https://zoom.us\\@evil.example/j/1234567890",
    "https://evil.example\\.zoom.us/j/1234567890",
    "https://zoom.us/j/1234567890\\..\\evil",
    "https://zoom.us%2f@evil.example/j/1",
    "https://[::1]/j/1234567890",
    "https://127.0.0.1/j/1234567890",
    // Pages of a service that are no meeting.
    "https://zoom.us",
    "https://zoom.us/",
    "https://zoom.us/pricing",
    "https://zoom.us/j/",
    "https://meet.google.com/",
    "https://meet.google.com/landing",
    "https://meet.google.com/abc-defg-hij/extra",
    "https://teams.microsoft.com/",
    "https://teams.microsoft.com/l/channel/19%3aabc/General",
    "https://www.webex.com/meet/sam",
    "https://webex.com/meet/sam",
    "https://company.webex.com/",
    "https://whereby.com/",
    "https://whereby.com/blog/working-remote",
    "https://www.whereby.com/information",
    "https://meet.jit.si/",
    "https://meet.jit.si/static/close.html",
    // No letters of another script in a link.
    "https://zoom.us/j/1234567890\u{430}",
    "https://z\u{43e}om.us/j/1234567890",
];

#[test]
fn what_is_no_meeting_link_is_not_found() {
    for text in NOT_MEETINGS {
        assert_eq!(find_in(text), None, "{text}");
    }
    let long = format!("https://zoom.us/j/1?pwd={}", "a".repeat(MAX_ID_CHARS));
    assert_eq!(find_in(&long), None);
}

#[test]
fn a_link_is_found_in_the_middle_of_a_text() {
    let texts = [
        "Join: https://meet.google.com/abc-defg-hij.",
        "(https://meet.google.com/abc-defg-hij)",
        "Klik hier om deel te nemen<https://meet.google.com/abc-defg-hij>",
        "Agenda https://example.com/agenda, vergadering https://meet.google.com/abc-defg-hij\nTot dan!",
        "\"https://meet.google.com/abc-defg-hij\"",
        "zie https://evil.example/https://zoom.us/j/1 of https://meet.google.com/abc-defg-hij!",
    ];
    for text in texts {
        let found = find_in(text).unwrap_or_else(|| panic!("a meeting in {text}"));
        assert_eq!(found.service(), Service::Meet, "{text}");
        assert_eq!(
            found.as_str(),
            "https://meet.google.com/abc-defg-hij",
            "{text}"
        );
    }
}

#[test]
fn the_link_of_the_event_goes_before_its_place_and_its_description() {
    let all = event(
        "UID:1\nDTSTART:20260305T090000Z\n\
         URL:https://zoom.us/j/111\n\
         LOCATION:https://meet.google.com/abc-defg-hij\n\
         DESCRIPTION:https://meet.jit.si/Kamer",
    );
    assert_eq!(find(&all).map(|link| link.service()), Some(Service::Zoom));

    let place = event(
        "UID:2\nDTSTART:20260305T090000Z\n\
         URL:https://example.com/agenda\n\
         LOCATION:Microsoft Teams\\; https://meet.google.com/abc-defg-hij\n\
         DESCRIPTION:https://meet.jit.si/Kamer",
    );
    assert_eq!(find(&place).map(|link| link.service()), Some(Service::Meet));

    let description = event(
        "UID:3\nDTSTART:20260305T090000Z\nLOCATION:Vergaderzaal 2\n\
         DESCRIPTION:Tot straks\\nhttps://meet.jit.si/Kamer\\nSam",
    );
    let found = find(&description).unwrap();
    assert_eq!(found.service(), Service::Jitsi);
    assert_eq!(found.as_str(), "https://meet.jit.si/Kamer");

    let none = event("UID:4\nDTSTART:20260305T090000Z\nLOCATION:Vergaderzaal 2");
    assert_eq!(find(&none), None);
}

#[test]
fn the_link_stays_out_of_debug_output() {
    let found = find_in("https://meet.jit.si/GeheimeKamer").unwrap();
    let shown = format!("{found:?}");
    assert!(shown.contains("Jitsi"));
    assert!(!shown.contains("Geheime"));
    assert!(!shown.contains("jit.si"));
}

#[test]
fn a_meeting_can_be_joined_from_a_few_minutes_before_until_it_ends() {
    let start = utc(2026, 3, 5, 9, 0);
    let end = utc(2026, 3, 5, 10, 0);
    let lead = JOIN_LEAD_MINUTES;
    assert_eq!(opens(start), start.plus(Span::minutes(-lead)));
    let minutes = |minutes: i64| start.plus(Span::minutes(minutes));
    let cases = [
        (-lead - 1, false),
        (-lead, true),
        (-1, true),
        (0, true),
        (59, true),
        (60, false),
        (61, false),
    ];
    for (after_start, expected) in cases {
        assert_eq!(
            can_join(minutes(after_start), start, end),
            expected,
            "{after_start}"
        );
    }
    // Right at the edge, to the second.
    assert!(!can_join(opens(start).plus(Span::seconds(-1)), start, end));
    assert!(can_join(end.plus(Span::seconds(-1)), start, end));
}

#[test]
fn every_service_has_a_label_that_names_it() {
    let services = [
        (Service::Teams, "Teams"),
        (Service::Zoom, "Zoom"),
        (Service::Meet, "Google Meet"),
        (Service::Webex, "Webex"),
        (Service::Jitsi, "Jitsi"),
        (Service::Whereby, "Whereby"),
    ];
    for (service, name) in services {
        for lang in [crate::strings::Lang::Nl, crate::strings::Lang::En] {
            assert!(service.label(lang).ends_with(name), "{name}");
        }
    }
}
