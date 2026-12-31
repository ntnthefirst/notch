//! Where a feed may send the request on to, and links that are never
//! asked.

use super::*;

#[test]
fn a_feed_is_followed_to_where_its_server_sends_the_request() {
    let mut fixture = Fixture::new();
    let work = fixture.subscribe(
        "Werk",
        "webcal://Calendar.Example.com/private-work/basic.ics#top",
    );
    let elsewhere = "https://feeds.example.net/private-work.ics";
    fixture.network.answer(moved(301, elsewhere));
    fixture
        .network
        .answer(Ok(fresh("Standup", Some("v1"), None)));
    fixture.network.answer(moved(301, elsewhere));
    fixture.network.answer(Ok(not_modified()));

    fixture.feeds.run(now(), false);
    assert_eq!(fixture.collect(1, now())[0].settled, Settled::Updated);
    assert_eq!(fixture.titles(work), ["Standup"]);
    // The part after `#` is not sent, and the name of the server is
    // written the one way servers are named.
    assert_eq!(fixture.network.asked(), [WORK, elsewhere]);

    // The version goes along to every address on the way.
    let later = after(SYNC_INTERVAL_MINUTES);
    fixture.feeds.run(later, false);
    assert_eq!(fixture.collect(1, later)[0].settled, Settled::Unchanged);
    let asked = fixture.network.requests();
    assert_eq!(asked.len(), 4);
    for request in &asked[2..] {
        assert_eq!(request.etag.as_deref(), Some("v1"));
        assert_eq!(request.accept, "text/calendar");
    }
    fixture.feeds.finish();
}

#[test]
fn a_feed_is_not_followed_away_from_https_or_into_the_local_network() {
    for target in [
        "http://calendar.example.com/private-work/basic.ics",
        "https://192.168.1.10/basic.ics",
        "https://localhost/basic.ics",
        "file:///C:/Users/me/agenda.ics",
    ] {
        let mut fixture = Fixture::new();
        let work = fixture.subscribe("Werk", WORK);
        fixture.network.answer(moved(302, target));
        fixture.feeds.run(now(), false);
        let reports = fixture.collect(1, now());
        assert_eq!(
            reports[0].settled,
            Settled::Failed(Failure::NotSecure),
            "{target}"
        );
        // Nothing was sent to where the server pointed.
        assert_eq!(fixture.network.asked(), [WORK], "{target}");
        assert!(fixture.titles(work).is_empty());
        fixture.feeds.finish();
    }
}

#[test]
fn a_link_the_app_will_not_ask_fails_without_a_request() {
    let links = [
        ("https://192.168.1.10/agenda.ics", Failure::Local),
        ("https://nas.local/agenda.ics", Failure::Local),
        ("https://localhost:8443/agenda.ics", Failure::Local),
        ("https://calendar.example.com/a/../b.ics", Failure::BadLink),
        ("https://calendar.example.com/{id}.ics", Failure::BadLink),
        ("https://calendar_example.com/a.ics", Failure::BadLink),
    ];
    for (link, failure) in links {
        let mut fixture = Fixture::new();
        fixture.subscribe("Werk", link);
        fixture.feeds.run(now(), false);
        let reports = fixture.collect(1, now());
        assert_eq!(reports[0].settled, Settled::Failed(failure), "{link}");
        assert!(fixture.network.asked().is_empty(), "{link}");
        fixture.feeds.finish();
    }
}
