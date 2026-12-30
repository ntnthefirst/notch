//! Calling by name, tried on the scripting objects that come with
//! Windows. They are loaded into the test itself: no program is started.

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CLSIDFromProgID};
use windows::core::w;

use super::*;
use crate::platform::com::{Apartment, Threading};

fn scripting(class: PCWSTR) -> Object {
    // SAFETY: the name is a null-terminated literal.
    let class = unsafe { CLSIDFromProgID(class) }.unwrap();
    Object::create(&class, CLSCTX_INPROC_SERVER).unwrap()
}

#[test]
fn properties_and_methods_are_reached_by_name() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let list = scripting(w!("Scripting.Dictionary"));
    assert_eq!(i32::try_from(&list.get("Count").unwrap()), Ok(0));

    // Arguments go by name, so their order does not matter.
    let pair = |key: &str, item: i32| vec![("Item", item.into()), ("Key", key.into())];
    list.call("Add", pair("first", 4)).unwrap();
    list.call("Add", pair("second", 7)).unwrap();
    assert_eq!(i32::try_from(&list.get("Count").unwrap()), Ok(2));
    let has = |key: &str| {
        let found = list.call("Exists", vec![("Key", key.into())]).unwrap();
        bool::try_from(&found).unwrap()
    };
    assert!(has("second"));
    assert!(!has("third"));

    // Keys are told apart by case until the list is told otherwise, and
    // that can only be set while it is empty.
    list.call("RemoveAll", Vec::new()).unwrap();
    list.set("CompareMode", 1).unwrap();
    assert_eq!(i32::try_from(&list.get("CompareMode").unwrap()), Ok(1));
    list.call("Add", pair("first", 4)).unwrap();
    assert!(has("FIRST"));
}

#[test]
fn a_failure_of_the_program_itself_keeps_its_own_number() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let list = scripting(w!("Scripting.Dictionary"));
    let pair = || vec![("Key", "same".into()), ("Item", 1.into())];
    list.call("Add", pair()).unwrap();
    // "This key is already associated with an element": number 457.
    let twice = list.call("Add", pair()).unwrap_err();
    assert_eq!(twice.code(), HRESULT((OWN_FAILURES | 457) as i32));

    assert!(list.get("NoSuchProperty").is_err());
    assert!(
        list.call("Add", vec![("NoSuchArgument", 1.into())])
            .is_err()
    );
    // A number is not an object.
    assert!(list.child("Count").is_err());
}

#[test]
fn an_object_is_taken_from_a_property_or_a_method() {
    let _com = Apartment::enter(Threading::Multi).unwrap();
    let files = scripting(w!("Scripting.FileSystemObject"));
    let drives = files.child("Drives").unwrap();
    assert!(i32::try_from(&drives.get("Count").unwrap()).unwrap() >= 1);

    let folder = env!("CARGO_MANIFEST_DIR");
    let found = files
        .call_for_object("GetFolder", vec![("FolderPath", folder.into())])
        .unwrap();
    let path = found.get("Path").unwrap().to_string();
    assert!(path.eq_ignore_ascii_case(folder), "{path}");
}

#[test]
fn short_failure_numbers_land_in_the_range_of_the_program() {
    assert_eq!(code_of(0, 5408), HRESULT(0x800a_1520_u32 as i32));
    assert_eq!(
        code_of(0x800a_03ec_u32 as i32, 9),
        HRESULT(0x800a_03ec_u32 as i32)
    );
}

#[test]
fn a_call_that_is_turned_away_is_made_again_for_a_while() {
    let mut calls = 0;
    let mut busy = |times: u32, code: HRESULT, limit: Duration| {
        calls = 0;
        let outcome = patiently(limit, || {
            calls += 1;
            if calls <= times {
                Err(Error::from_hresult(code))
            } else {
                Ok(calls)
            }
        });
        (outcome.map_err(|error| error.code()), calls)
    };
    let long = Duration::from_secs(60);
    for code in TURNED_AWAY {
        assert_eq!(busy(2, code, long), (Ok(3), 3));
    }
    // One that stays busy is reported, after trying at least once.
    let code = RPC_E_CALL_REJECTED;
    assert_eq!(busy(u32::MAX, code, Duration::ZERO), (Err(code), 1));
    // Any other failure is no reason to try again.
    let code = DISP_E_EXCEPTION;
    assert_eq!(busy(1, code, long), (Err(code), 1));
}
