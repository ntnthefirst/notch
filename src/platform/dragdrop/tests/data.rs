//! The data object that carries files out of the panel.

use std::thread;

use windows::Win32::Foundation::{
    DATA_S_SAMEFORMATETC, DV_E_FORMATETC, DV_E_TYMED, E_INVALIDARG, E_NOTIMPL, E_POINTER,
    OLE_E_ADVISENOTSUPPORTED, RPC_E_WRONG_THREAD, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{
    DATADIR_GET, DATADIR_SET, DVTARGETDEVICE, FORMATETC, IDataObject, STGMEDIUM, STGMEDIUM_0,
    TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::UI::Shell::SHCreateMemStream;

use super::super::data::FileData;
use super::super::memory::{Global, Medium};
use super::super::read;
use super::{PRIVATE_FORMAT, files, listed, put, put_text, references};
use crate::platform::dragdrop::formats;
use crate::shelf::payload::Payload;

fn query(data: &IDataObject, format: &FORMATETC) -> windows::core::HRESULT {
    // SAFETY: the data object is alive and the format outlives the call.
    unsafe { data.QueryGetData(format) }
}

fn get(data: &IDataObject, format: &FORMATETC) -> windows::core::Result<Medium> {
    // SAFETY: as above; the medium that comes back is released by
    // `Medium`.
    unsafe { data.GetData(format) }.map(Medium::new)
}

fn start_of(medium: &Medium, length: usize) -> Vec<u8> {
    medium.with_bytes(|bytes| bytes[..length].to_vec()).unwrap()
}

fn as_stream(format: FORMATETC) -> FORMATETC {
    FORMATETC {
        tymed: TYMED_ISTREAM.0 as u32,
        ..format
    }
}

#[test]
fn it_offers_the_files_and_nothing_else() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let files_format = formats::in_memory(formats::FILES);
    assert_eq!(query(&data, &files_format), S_OK);
    assert_eq!(
        query(&data, &formats::in_memory(formats::TEXT)),
        DV_E_FORMATETC
    );
    assert_eq!(query(&data, &as_stream(files_format)), DV_E_TYMED);
    // SAFETY: a null format is what this call is about.
    assert_eq!(unsafe { data.QueryGetData(std::ptr::null()) }, E_POINTER);
    assert_eq!(listed(&data), [(formats::FILES.0, TYMED_HGLOBAL.0 as u32)]);
}

#[test]
fn the_files_come_out_as_they_went_in() {
    let dragged = files(&["a b.png", "caf\u{e9}.pdf", "folder"]);
    let data = FileData::offering(&dragged).unwrap();
    assert_eq!(read::payload(&data), Some(Payload::Files(dragged)));
}

#[test]
fn every_asker_gets_a_block_of_its_own() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let format = formats::in_memory(formats::FILES);
    let first = get(&data, &format).unwrap();
    let second = get(&data, &format).unwrap();
    assert_ne!(first.global(), second.global());
    // Handing out blocks takes no reference on the data object.
    assert_eq!(references(&data), 1);
}

#[test]
fn asking_for_what_is_not_there_fails_with_the_reason() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let files_format = formats::in_memory(formats::FILES);
    let code = |format: &FORMATETC| get(&data, format).map(drop).unwrap_err().code();
    assert_eq!(code(&formats::in_memory(formats::TEXT)), DV_E_FORMATETC);
    assert_eq!(code(&as_stream(files_format)), DV_E_TYMED);
    // SAFETY: a null format is what this call is about.
    let null = unsafe { data.GetData(std::ptr::null()) };
    assert_eq!(null.map(drop).unwrap_err().code(), E_POINTER);
}

#[test]
fn a_drag_without_usable_files_cannot_be_made() {
    let relative = [std::path::PathBuf::from("relative.txt")];
    assert_eq!(
        FileData::offering(&relative).unwrap_err().code(),
        E_INVALIDARG
    );
    assert_eq!(FileData::offering(&[]).unwrap_err().code(), E_INVALIDARG);
}

#[test]
fn it_keeps_what_it_is_handed() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    put(&data, PRIVATE_FORMAT, b"kept for the shell");
    let format = formats::in_memory(PRIVATE_FORMAT);
    assert_eq!(query(&data, &format), S_OK);
    assert_eq!(
        start_of(&get(&data, &format).unwrap(), 18),
        b"kept for the shell"
    );

    // The same format again replaces what was there.
    put(&data, PRIVATE_FORMAT, b"newer");
    assert_eq!(start_of(&get(&data, &format).unwrap(), 5), b"newer");
    let expected = [
        (formats::FILES.0, TYMED_HGLOBAL.0 as u32),
        (PRIVATE_FORMAT.0, TYMED_HGLOBAL.0 as u32),
    ];
    assert_eq!(listed(&data), expected);
}

#[test]
fn a_medium_it_is_not_told_to_release_stays_with_the_caller() {
    let data = FileData::empty();
    let format = formats::in_memory(PRIVATE_FORMAT);
    let ours = Medium::new(Global::holding(b"still ours").unwrap().into_medium());
    // SAFETY: both structures are valid for the call. With `false` the
    // medium stays ours, and `Medium` releases it at the end.
    unsafe { data.SetData(&format, &raw const *ours.raw(), false) }.unwrap();
    // The data object has its own copy, in another block.
    let theirs = get(&data, &format).unwrap();
    assert_ne!(theirs.global(), ours.global());
    assert_eq!(start_of(&theirs, 10), b"still ours");
    assert_eq!(start_of(&ours, 10), b"still ours");
}

#[test]
fn a_stream_is_kept_and_let_go_of_again() {
    // SAFETY: the call copies the bytes it is given.
    let stream = unsafe { SHCreateMemStream(Some(b"context")) }.unwrap();
    assert_eq!(references(&stream), 1);
    let data = FileData::empty();
    let format = as_stream(formats::in_memory(PRIVATE_FORMAT));
    let medium = STGMEDIUM {
        tymed: TYMED_ISTREAM.0 as u32,
        u: STGMEDIUM_0 {
            pstm: std::mem::ManuallyDrop::new(Some(stream.clone())),
        },
        pUnkForRelease: std::mem::ManuallyDrop::new(None),
    };
    // SAFETY: both structures are valid for the call. With `true` the
    // data object takes over the reference that the medium holds.
    unsafe { data.SetData(&format, &medium, true) }.unwrap();
    assert_eq!(references(&stream), 2);
    assert_eq!(query(&data, &format), S_OK);
    assert_eq!(
        query(&data, &formats::in_memory(PRIVATE_FORMAT)),
        DV_E_TYMED
    );

    let handed_out = get(&data, &format).unwrap();
    assert_eq!(references(&stream), 3);
    drop(handed_out);
    assert_eq!(references(&stream), 2);
    drop(data);
    assert_eq!(references(&stream), 1);
}

#[test]
fn a_medium_it_cannot_keep_is_refused_and_not_taken_over() {
    let data = FileData::empty();
    let format = formats::in_memory(PRIVATE_FORMAT);
    // SAFETY: both structures are valid for the call; an empty medium
    // owns nothing that could be released twice.
    let refused = unsafe { data.SetData(&format, &STGMEDIUM::default(), true) };
    assert_eq!(refused.unwrap_err().code(), DV_E_TYMED);
    assert!(listed_or_none(&data).is_empty());
    // SAFETY: null pointers are what these calls are about.
    let null = unsafe { data.SetData(std::ptr::null(), std::ptr::null(), true) };
    assert_eq!(null.unwrap_err().code(), E_POINTER);
}

/// Like `listed`, for a data object that may hold nothing: the shell
/// refuses to make a list of no formats.
fn listed_or_none(data: &IDataObject) -> Vec<(u16, u32)> {
    // SAFETY: the data object is alive.
    match unsafe { data.EnumFormatEtc(DATADIR_GET.0 as u32) } {
        Ok(_) => listed(data),
        Err(_) => Vec::new(),
    }
}

#[test]
fn every_way_to_ask_for_a_format_gives_the_same_data() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let mut device = DVTARGETDEVICE::default();
    let given = FORMATETC {
        ptd: &raw mut device,
        ..formats::in_memory(formats::FILES)
    };
    let mut same = FORMATETC::default();
    // SAFETY: both pointers are valid for the call.
    let answer = unsafe { data.GetCanonicalFormatEtc(&given, &mut same) };
    assert_eq!(answer, DATA_S_SAMEFORMATETC);
    assert_eq!(same, formats::in_memory(formats::FILES));
    // SAFETY: null pointers are what this call is about.
    let null = unsafe { data.GetCanonicalFormatEtc(std::ptr::null(), std::ptr::null_mut()) };
    assert_eq!(null, E_POINTER);
}

#[test]
fn what_it_does_not_do_is_said_plainly() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let format = formats::in_memory(formats::FILES);
    // SAFETY: the pointers are valid, and every call is refused before
    // it would use them.
    unsafe {
        let mut medium = STGMEDIUM::default();
        let here = data.GetDataHere(&format, &mut medium);
        assert_eq!(here.unwrap_err().code(), E_NOTIMPL);
        let set = data.EnumFormatEtc(DATADIR_SET.0 as u32);
        assert_eq!(set.map(drop).unwrap_err().code(), E_NOTIMPL);
        let advise = data.DAdvise(&format, 0, None);
        assert_eq!(advise.unwrap_err().code(), OLE_E_ADVISENOTSUPPORTED);
        let unadvise = data.DUnadvise(1);
        assert_eq!(unadvise.unwrap_err().code(), OLE_E_ADVISENOTSUPPORTED);
        let list = data.EnumDAdvise();
        assert_eq!(list.map(drop).unwrap_err().code(), OLE_E_ADVISENOTSUPPORTED);
    }
}

#[test]
fn text_can_be_carried_too() {
    let data = FileData::empty();
    assert_eq!(read::payload(&data), None);
    put_text(&data, "remember the milk");
    let expected = Payload::Text("remember the milk".to_owned());
    assert_eq!(read::payload(&data), Some(expected));
}

/// Lets a test take a COM pointer to another thread, which the types
/// rightly do not allow by themselves.
struct Smuggled(IDataObject);
// SAFETY: this is the mistake the test is about. The data object answers
// a call from the wrong thread without touching its state, and the
// pointer comes back to its own thread before it is dropped.
unsafe impl Send for Smuggled {}

#[test]
fn a_call_from_another_thread_is_turned_down() {
    let smuggled = Smuggled(FileData::offering(&files(&["a.png"])).unwrap());
    let format = formats::in_memory(formats::FILES);
    assert_eq!(query(&smuggled.0, &format), S_OK);
    let (smuggled, answers) = thread::spawn(move || {
        let smuggled = smuggled;
        let format = formats::in_memory(formats::FILES);
        let asked = query(&smuggled.0, &format);
        let got = get(&smuggled.0, &format).map(drop).unwrap_err().code();
        (smuggled, [asked, got])
    })
    .join()
    .unwrap();
    assert_eq!(answers, [RPC_E_WRONG_THREAD, RPC_E_WRONG_THREAD]);
    // Back on its own thread it works as before.
    assert_eq!(query(&smuggled.0, &format), S_OK);
    assert_ne!(query(&smuggled.0, &format), S_FALSE);
}
