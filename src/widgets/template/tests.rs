use super::*;
use crate::json::parse;

fn params() -> Params {
    let mut params = Params::new();
    params.add("place", "Gent");
    params.add("repo", "rust lang/rust?x=1&y=#z");
    params
}

fn data() -> Value {
    parse(
        r#"{
            "current": {"temp": 18.46, "wind": 12, "sky": "half bewolkt"},
            "stars": 15300,
            "share": 0.425,
            "open": true,
            "closed": false,
            "days": [{"max": 21}, {"max": 23.5}],
            "nothing": null,
            "huge": 1e300,
            "odd": "line one\nline two\u0007\u202e!"
        }"#,
    )
    .unwrap()
}

fn render(text: &str, lang: Lang) -> Rendered {
    Template::parse(text, &params())
        .unwrap()
        .render(Some(&data()), lang)
}

fn shown(text: &str) -> String {
    let rendered = render(text, Lang::En);
    assert!(!rendered.missing, "{text}");
    rendered.text
}

#[test]
fn text_without_placeholders_stays_as_it_is() {
    for text in ["", "Weer", "50% {klaar}", "a } b { c", "}} alone"] {
        let template = Template::parse(text, &params()).unwrap();
        assert!(!template.uses_data(), "{text}");
        assert_eq!(template.render(None, Lang::Nl).text, text);
        assert!(!template.render(None, Lang::Nl).missing);
    }
}

#[test]
fn a_path_is_followed_through_objects_and_lists() {
    assert_eq!(shown("{{current.sky}}"), "half bewolkt");
    assert_eq!(shown("{{ current.wind }} km/h"), "12 km/h");
    assert_eq!(shown("{{days.0.max}} / {{days.1.max}}"), "21 / 23.5");
    assert!(Template::parse("{{stars}}", &params()).unwrap().uses_data());
}

#[test]
fn numbers_follow_the_language() {
    assert_eq!(render("{{current.temp}}", Lang::En).text, "18.46");
    assert_eq!(render("{{current.temp}}", Lang::Nl).text, "18,46");
    assert_eq!(render("{{current.temp | fixed:1}}", Lang::Nl).text, "18,5");
}

#[test]
fn the_filters_format_numbers() {
    assert_eq!(shown("{{current.temp | fixed}}"), "18");
    assert_eq!(shown("{{current.temp|fixed:1}}"), "18.5");
    assert_eq!(shown("{{ current.temp | fixed : 3 }}"), "18.460");
    assert_eq!(shown("{{stars | compact}}"), "15.3k");
    assert_eq!(shown("{{share | percent}}"), "43%");
    assert_eq!(shown("{{share | percent:1}}"), "42.5%");
}

#[test]
fn booleans_read_as_yes_and_no() {
    assert_eq!(render("{{open}}/{{closed}}", Lang::Nl).text, "ja/nee");
    assert_eq!(render("{{open}}/{{closed}}", Lang::En).text, "yes/no");
}

#[test]
fn what_is_missing_shows_as_a_dash() {
    for text in [
        "{{absent}}",
        "{{current.rain}}",
        "{{days.2.max}}",
        "{{nothing}}",
        "{{current}}",
        "{{days}}",
        "{{huge}}",
        "{{huge | compact}}",
        "{{current.sky | fixed:1}}",
        "{{open | percent}}",
    ] {
        let rendered = render(text, Lang::En);
        assert!(rendered.missing, "{text}");
        assert_eq!(rendered.text, "\u{2014}", "{text}");
    }
    let rendered = render("Wind {{current.gust}} km/h, {{current.wind}}", Lang::Nl);
    assert!(rendered.missing);
    assert_eq!(rendered.text, "Wind \u{2014} km/h, 12");
}

#[test]
fn without_data_every_value_is_missing() {
    let template = Template::parse("{{stars | compact}} sterren", &params()).unwrap();
    let rendered = template.render(None, Lang::Nl);
    assert!(rendered.missing);
    assert_eq!(rendered.text, "\u{2014} sterren");
}

#[test]
fn text_from_a_server_is_made_fit_to_show() {
    // Line breaks become spaces; control characters and the mark that
    // reverses the reading direction are dropped.
    assert_eq!(shown("{{odd}}"), "line one line two!");
}

#[test]
fn long_text_from_a_server_is_cut_off() {
    let long = "x".repeat(5000);
    let data = parse(&format!(r#"{{"long":"{long}"}}"#)).unwrap();
    let template = Template::parse("{{long}}", &params()).unwrap();
    let rendered = template.render(Some(&data), Lang::En);
    assert_eq!(rendered.text.chars().count(), VALUE_MAX_CHARS);
    assert!(rendered.text.ends_with('\u{2026}'));

    let eight = "{{long}}".repeat(TEMPLATE_VALUES_MAX);
    let rendered = Template::parse(&eight, &params())
        .unwrap()
        .render(Some(&data), Lang::En);
    assert_eq!(rendered.text.chars().count(), RENDER_MAX_CHARS);
}

#[test]
fn script_like_text_is_only_text() {
    let data = parse(r#"{"x":"<script>alert(1)</script>","y":"{{stars}}","z":"${7*7}"}"#).unwrap();
    let template = Template::parse("{{x}} {{y}} {{z}}", &params()).unwrap();
    // What comes out of the data is never read as a template again.
    assert_eq!(
        template.render(Some(&data), Lang::En).text,
        "<script>alert(1)</script> {{stars}} ${7*7}"
    );
}

#[test]
fn parameters_are_filled_in_while_reading() {
    let template = Template::parse("Weer in {{param.place}}", &params()).unwrap();
    assert!(!template.uses_data());
    assert_eq!(template.render(None, Lang::Nl).text, "Weer in Gent");
    assert_eq!(
        Template::parse("{{ param.place }}: {{current.temp | fixed}}", &params())
            .unwrap()
            .render(Some(&data()), Lang::Nl)
            .text,
        "Gent: 18"
    );
}

#[test]
fn a_parameter_is_not_read_as_a_template_again() {
    let mut params = Params::new();
    params.add("trick", "{{stars}}");
    let template = Template::parse("{{param.trick}}", &params).unwrap();
    assert!(!template.uses_data());
    assert_eq!(template.render(Some(&data()), Lang::En).text, "{{stars}}");
}

#[test]
fn broken_templates_are_refused() {
    let cases = [
        ("{{stars", TemplateError::Unclosed),
        ("a {{ b", TemplateError::Unclosed),
        ("{{}}", TemplateError::BadPath),
        ("{{ }}", TemplateError::BadPath),
        ("{{.}}", TemplateError::BadPath),
        ("{{a..b}}", TemplateError::BadPath),
        ("{{a.}}", TemplateError::BadPath),
        ("{{a b}}", TemplateError::BadPath),
        ("{{a[0]}}", TemplateError::BadPath),
        ("{{a + b}}", TemplateError::BadPath),
        ("{{a.b()}}", TemplateError::BadPath),
        ("{{#each days}}", TemplateError::BadPath),
        ("{{ {{a}} }}", TemplateError::BadPath),
        ("{{a | upper}}", TemplateError::UnknownFilter),
        ("{{a | }}", TemplateError::UnknownFilter),
        ("{{a | fixed | compact}}", TemplateError::UnknownFilter),
        ("{{a | eval:1}}", TemplateError::UnknownFilter),
        ("{{a | fixed:}}", TemplateError::BadArgument),
        ("{{a | fixed:x}}", TemplateError::BadArgument),
        ("{{a | fixed:-1}}", TemplateError::BadArgument),
        ("{{a | fixed:+1}}", TemplateError::BadArgument),
        ("{{a | fixed:7}}", TemplateError::BadArgument),
        ("{{a | fixed:300}}", TemplateError::BadArgument),
        ("{{a | compact:1}}", TemplateError::BadArgument),
        ("{{param.missing}}", TemplateError::UnknownParam),
        ("{{param.}}", TemplateError::UnknownParam),
        ("{{param.place | fixed}}", TemplateError::ParamFilter),
    ];
    for (text, error) in cases {
        assert_eq!(
            Template::parse(text, &params()).err(),
            Some(error),
            "{text}"
        );
    }
}

#[test]
fn paths_have_a_length_and_a_depth() {
    let deep = ["a"; PATH_MAX_PARTS].join(".");
    assert!(Template::parse(&format!("{{{{{deep}}}}}"), &params()).is_ok());
    let deeper = ["a"; PATH_MAX_PARTS + 1].join(".");
    assert_eq!(
        Template::parse(&format!("{{{{{deeper}}}}}"), &params()).err(),
        Some(TemplateError::BadPath)
    );
    let long = "a".repeat(PATH_MAX_CHARS + 1);
    assert_eq!(
        Template::parse(&format!("{{{{{long}}}}}"), &params()).err(),
        Some(TemplateError::BadPath)
    );
}

#[test]
fn a_text_holds_only_so_many_placeholders() {
    let most = "{{a}}".repeat(TEMPLATE_VALUES_MAX);
    assert!(Template::parse(&most, &params()).is_ok());
    let more = "{{a}}".repeat(TEMPLATE_VALUES_MAX + 1);
    assert_eq!(
        Template::parse(&more, &params()).err(),
        Some(TemplateError::TooMany)
    );
    let parameters = "{{param.place}}".repeat(TEMPLATE_VALUES_MAX + 1);
    assert_eq!(
        Template::parse(&parameters, &params()).err(),
        Some(TemplateError::TooMany)
    );
}

#[test]
fn filling_takes_parameters_only() {
    assert_eq!(fill("{{param.place}}!", &params()).as_deref(), Ok("Gent!"));
    assert_eq!(
        fill("no placeholders", &params()).as_deref(),
        Ok("no placeholders")
    );
    assert_eq!(fill("{{stars}}", &params()), Err(TemplateError::DataHere));
    assert_eq!(
        fill("{{param.x}}", &params()),
        Err(TemplateError::UnknownParam)
    );
}

#[test]
fn a_parameter_in_a_link_cannot_change_the_address() {
    assert_eq!(
        fill_url("https://api.example.com/repos/{{param.repo}}", &params()).as_deref(),
        Ok("https://api.example.com/repos/rust%20lang%2Frust%3Fx%3D1%26y%3D%23z")
    );
    let mut params = Params::new();
    params.add("host", "evil.example/@");
    params.add("safe", "Az09-._~");
    params.add("word", "caf\u{e9}");
    assert_eq!(
        fill_url("https://{{param.host}}api.example.com/", &params).as_deref(),
        Ok("https://evil.example%2F%40api.example.com/")
    );
    assert_eq!(
        fill_url("{{param.safe}}", &params).as_deref(),
        Ok("Az09-._~")
    );
    assert_eq!(
        fill_url("{{param.word}}", &params).as_deref(),
        Ok("caf%C3%A9")
    );
    assert_eq!(
        fill_url("https://a.example/{{stars}}", &params),
        Err(TemplateError::DataHere)
    );
}

#[test]
fn a_single_path_is_one_placeholder_and_nothing_else() {
    let single = |text: &str| single_path(text, &params());
    assert_eq!(
        single("{{memory.percent}}"),
        Ok(Some("memory.percent".to_owned()))
    );
    assert_eq!(single("  {{ cpu }} "), Ok(Some("cpu".to_owned())));
    for text in [
        "",
        "42",
        "cpu",
        "{{cpu}}%",
        "{{cpu}}{{cpu}}",
        "{{cpu | fixed:1}}",
        "{{param.place}}",
    ] {
        assert_eq!(single(text), Ok(None), "{text}");
    }
    assert_eq!(single("{{cpu"), Err(TemplateError::Unclosed));
}

#[test]
fn marks_that_hide_or_reorder_text_are_not_plain() {
    for character in ['a', ' ', '\u{e9}', '\u{2014}', '\u{b0}', '\u{4e2d}'] {
        assert!(is_plain(character), "{character:?}");
    }
    for character in [
        '\0', '\n', '\t', '\u{7f}', '\u{85}', '\u{200b}', '\u{200e}', '\u{202e}', '\u{2066}',
        '\u{2028}', '\u{feff}',
    ] {
        assert!(!is_plain(character), "{character:?}");
    }
}

#[test]
fn every_error_has_a_sentence() {
    let errors = [
        TemplateError::Unclosed,
        TemplateError::BadPath,
        TemplateError::UnknownFilter,
        TemplateError::BadArgument,
        TemplateError::UnknownParam,
        TemplateError::TooMany,
        TemplateError::ParamFilter,
        TemplateError::DataHere,
    ];
    let mut seen = Vec::new();
    for error in errors {
        assert!(!seen.contains(&error.text()), "{error:?}");
        seen.push(error.text());
    }
}

#[test]
fn degrees_follow_the_unit_of_the_region() {
    let template = Template::parse("{{t | degrees:1}}", &Params::default()).unwrap();
    assert!(template.in_degrees());
    let data = crate::json::parse(r#"{"t": 12.5}"#).unwrap();
    let shown = |fahrenheit| template.render_in(Some(&data), Lang::En, fahrenheit).text;
    assert_eq!(shown(false), "12.5");
    assert_eq!(shown(true), "54.5");
}
