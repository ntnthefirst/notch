//! Reading what another program drags over the panel.
//!
//! Files come first: a drag that carries both files and text is a drag of
//! files. Anything that is neither is not for the panel.

use std::path::PathBuf;

use windows::Win32::Foundation::S_OK;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::CLIPBOARD_FORMAT;

use super::formats;
use super::memory::Medium;
use crate::shelf::payload::{Offer, Payload};

/// What a drag offers, as far as can be told without taking its text.
pub(super) fn offer(data: &IDataObject) -> Option<Offer> {
    if let Some(paths) = files(data) {
        return Some(Offer::Files(paths));
    }
    has(data, formats::TEXT).then_some(Offer::Text)
}

/// What was dropped, in full.
pub(super) fn payload(data: &IDataObject) -> Option<Payload> {
    if let Some(paths) = files(data) {
        return Some(Payload::Files(paths));
    }
    text(data).map(Payload::Text)
}

fn files(data: &IDataObject) -> Option<Vec<PathBuf>> {
    let medium = get(data, formats::FILES)?;
    // SAFETY: the block comes from a data object that was asked for a
    // list of files, and the medium keeps it alive during the call.
    unsafe { formats::files_in(medium.global()?) }
}

fn text(data: &IDataObject) -> Option<String> {
    get(data, formats::TEXT)?.with_bytes(formats::text_in)?
}

/// Whether the data object says it can hand out `format`, without
/// making it do so.
fn has(data: &IDataObject, format: CLIPBOARD_FORMAT) -> bool {
    // SAFETY: the data object is a live COM object and the description
    // of the format outlives the call.
    unsafe { data.QueryGetData(&formats::in_memory(format)) == S_OK }
}

/// Asks the data object for `format` in a global memory block. The
/// medium that comes back releases itself.
fn get(data: &IDataObject, format: CLIPBOARD_FORMAT) -> Option<Medium> {
    if !has(data, format) {
        return None;
    }
    // SAFETY: as in `has`. The medium that comes back is owned by the
    // caller, which `Medium` takes care of.
    let medium = unsafe { data.GetData(&formats::in_memory(format)) }.ok()?;
    Some(Medium::new(medium))
}
