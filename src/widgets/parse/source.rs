//! Reading where a widget's data comes from, and how often.

use crate::net::{HttpsUrl, Purpose, UrlError};
use crate::theme::clock::SECOND_MS;
use crate::theme::widgets::{
    LABEL_MAX_CHARS, LOCAL_REFRESH_DEFAULT_MS, LOCAL_REFRESH_MIN_MS, REFRESH_DEFAULT_MS,
    REFRESH_MAX_MS, REFRESH_MIN_MS, URL_MAX_CHARS,
};
use crate::widgets::local::countdown::{Countdown, Moment};
use crate::widgets::model::Source;
use crate::widgets::template::{Params, fill, fill_url};

use super::fields::Fields;
use super::problem::{Problem, Reason};

#[derive(Clone, Copy)]
enum Kind {
    Https,
    System,
    Countdown,
    Checklist,
}

const KINDS: [(&str, Kind); 4] = [
    ("https", Kind::Https),
    ("system", Kind::System),
    ("countdown", Kind::Countdown),
    ("checklist", Kind::Checklist),
];

pub(super) fn read(fields: &mut Fields<'_>, params: &Params) -> Result<Option<Source>, Problem> {
    let Some(value) = fields.get("source") else {
        return Ok(None);
    };
    let mut inner = Fields::open(value, &fields.at("source"))?;
    let kind = inner
        .choice("type", &KINDS)?
        .ok_or_else(|| inner.fail("type", Reason::Missing))?;
    let source = match kind {
        Kind::Https => Source::Https(url(&mut inner, "url", params, Purpose::Source)?),
        Kind::System => Source::System,
        Kind::Countdown => Source::Countdown(countdown(&mut inner, params)?),
        Kind::Checklist => Source::Checklist,
    };
    inner.close()?;
    Ok(Some(source))
}

/// Reads a required address. Parameters are filled in first; nothing from
/// the widget's data can end up in an address. The limit on its length
/// holds for the address as it is used, with the parameters in it.
pub(super) fn url(
    fields: &mut Fields<'_>,
    key: &'static str,
    params: &Params,
    purpose: Purpose,
) -> Result<HttpsUrl, Problem> {
    let text = fields
        .text(key, URL_MAX_CHARS)?
        .ok_or_else(|| fields.fail(key, Reason::Missing))?;
    let filled =
        fill_url(text, params).map_err(|error| fields.fail(key, Reason::Template(error)))?;
    if filled.len() > URL_MAX_CHARS {
        return Err(fields.fail(key, Reason::Url(UrlError::TooLong)));
    }
    HttpsUrl::parse(&filled, purpose).map_err(|error| fields.fail(key, Reason::Url(error)))
}

fn countdown(fields: &mut Fields<'_>, params: &Params) -> Result<Countdown, Problem> {
    let to = moment(fields, "to", params)?.ok_or_else(|| fields.fail("to", Reason::Missing))?;
    let from = moment(fields, "from", params)?;
    if from.is_some_and(|from| from >= to) {
        return Err(fields.fail("from", Reason::DateOrder));
    }
    Ok(Countdown { to, from })
}

fn moment(
    fields: &mut Fields<'_>,
    key: &'static str,
    params: &Params,
) -> Result<Option<Moment>, Problem> {
    let Some(text) = fields.text(key, LABEL_MAX_CHARS)? else {
        return Ok(None);
    };
    let filled = fill(text, params).map_err(|error| fields.fail(key, Reason::Template(error)))?;
    Moment::parse(&filled)
        .map(Some)
        .ok_or_else(|| fields.fail(key, Reason::BadDate))
}

/// Reads `refresh`, in seconds, and gives the time data stays fresh in
/// milliseconds. A source on the network has a higher minimum than one on
/// this computer; a widget whose data only changes when the user acts has
/// no refresh at all.
pub(super) fn refresh(
    fields: &mut Fields<'_>,
    source: Option<&Source>,
) -> Result<Option<u64>, Problem> {
    let (min_ms, default_ms) = match source {
        Some(Source::Https(_)) => (REFRESH_MIN_MS, REFRESH_DEFAULT_MS),
        Some(Source::System | Source::Countdown(_)) => {
            (LOCAL_REFRESH_MIN_MS, LOCAL_REFRESH_DEFAULT_MS)
        }
        Some(Source::Checklist) | None => {
            return match fields.get("refresh") {
                Some(_) => Err(fields.fail("refresh", Reason::NoRefresh)),
                None => Ok(None),
            };
        }
    };
    let seconds = fields.whole("refresh", min_ms / SECOND_MS, REFRESH_MAX_MS / SECOND_MS)?;
    Ok(Some(
        seconds.map_or(default_ms, |seconds| seconds * SECOND_MS),
    ))
}
