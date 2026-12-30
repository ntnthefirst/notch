//! The drop target, called the way OLE calls it.

use std::cell::RefCell;
use std::rc::Rc;
use std::thread;

use windows::Win32::Foundation::{DRAGDROP_E_INVALIDHWND, E_POINTER, HWND, RPC_E_WRONG_THREAD};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE, IDropTarget,
};
use windows::Win32::System::SystemServices::MK_LBUTTON;

use super::super::data::FileData;
use super::super::ole::Ole;
use super::super::target::{DropEvent, DropRegistration, Target};
use super::{
    EVERYTHING, PRIVATE_FORMAT, Recorder, at, enter, files, leave, let_go, over, put, put_text,
    references, seen_at,
};
use crate::shelf::payload::{Feedback, Offer, Payload};

#[test]
fn a_drag_of_files_is_reported_step_by_step() {
    let dragged = files(&["a.png", "b.pdf"]);
    let data = FileData::offering(&dragged).unwrap();
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();

    assert_eq!(
        enter(&target, &data, at(10, 20), EVERYTHING),
        DROPEFFECT_COPY
    );
    let entered = DropEvent::Enter {
        offer: Offer::Files(dragged.clone()),
        at: seen_at(10, 20),
    };
    assert_eq!(recorder.take(), [entered]);

    recorder.answer.set(Feedback::Link);
    assert_eq!(over(&target, at(11, 21), EVERYTHING), DROPEFFECT_LINK);
    assert_eq!(
        recorder.take(),
        [DropEvent::Over {
            at: seen_at(11, 21)
        }]
    );

    assert_eq!(
        let_go(&target, &data, at(12, 22), EVERYTHING),
        DROPEFFECT_LINK
    );
    let dropped = DropEvent::Drop {
        payload: Payload::Files(dragged),
        at: seen_at(12, 22),
    };
    assert_eq!(recorder.take(), [dropped]);

    // The drag is over: nothing more is reported for it.
    assert_eq!(over(&target, at(13, 23), EVERYTHING), DROPEFFECT_NONE);
    leave(&target);
    assert_eq!(recorder.take(), []);
}

#[test]
fn dropped_text_is_reported_as_text() {
    let data = FileData::empty();
    put_text(&data, "buy bread");
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();

    assert_eq!(enter(&target, &data, at(1, 2), EVERYTHING), DROPEFFECT_COPY);
    let entered = DropEvent::Enter {
        offer: Offer::Text,
        at: seen_at(1, 2),
    };
    assert_eq!(recorder.take(), [entered]);

    assert_eq!(
        let_go(&target, &data, at(3, 4), EVERYTHING),
        DROPEFFECT_COPY
    );
    let dropped = DropEvent::Drop {
        payload: Payload::Text("buy bread".to_owned()),
        at: seen_at(3, 4),
    };
    assert_eq!(recorder.take(), [dropped]);
}

#[test]
fn files_win_over_text_when_a_drag_carries_both() {
    let dragged = files(&["a.png"]);
    let data = FileData::offering(&dragged).unwrap();
    put_text(&data, "C:\\dragged\\a.png");
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();

    enter(&target, &data, at(0, 0), EVERYTHING);
    let_go(&target, &data, at(0, 0), EVERYTHING);
    let events = recorder.take();
    assert!(matches!(
        &events[0],
        DropEvent::Enter {
            offer: Offer::Files(_),
            ..
        }
    ));
    assert!(matches!(
        &events[1],
        DropEvent::Drop {
            payload: Payload::Files(_),
            ..
        }
    ));
}

#[test]
fn the_answer_stays_within_what_the_other_program_permits() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();
    let move_only = DROPEFFECT_MOVE;
    let copy_or_move = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0);
    let link_or_move = DROPEFFECT(DROPEFFECT_LINK.0 | DROPEFFECT_MOVE.0);

    let cases = [
        (Feedback::Copy, EVERYTHING, DROPEFFECT_COPY),
        (Feedback::Link, EVERYTHING, DROPEFFECT_LINK),
        (Feedback::None, EVERYTHING, DROPEFFECT_NONE),
        // The nearest thing that is permitted.
        (Feedback::Link, copy_or_move, DROPEFFECT_COPY),
        (Feedback::Copy, link_or_move, DROPEFFECT_LINK),
        // Never a move: the file would leave the place it is kept.
        (Feedback::Copy, move_only, DROPEFFECT_NONE),
        (Feedback::Link, move_only, DROPEFFECT_NONE),
        (Feedback::Copy, DROPEFFECT_NONE, DROPEFFECT_NONE),
    ];
    for (answer, permitted, expected) in cases {
        recorder.answer.set(answer);
        assert_eq!(enter(&target, &data, at(0, 0), permitted), expected);
        assert_eq!(over(&target, at(0, 0), permitted), expected);
        assert_eq!(let_go(&target, &data, at(0, 0), permitted), expected);
    }
}

#[test]
fn a_drag_of_something_else_is_refused_without_a_word() {
    let data = FileData::empty();
    put(&data, PRIVATE_FORMAT, b"not for the panel");
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();

    assert_eq!(enter(&target, &data, at(0, 0), EVERYTHING), DROPEFFECT_NONE);
    assert_eq!(over(&target, at(0, 0), EVERYTHING), DROPEFFECT_NONE);
    assert_eq!(
        let_go(&target, &data, at(0, 0), EVERYTHING),
        DROPEFFECT_NONE
    );
    leave(&target);
    assert_eq!(recorder.take(), []);
}

#[test]
fn a_drag_without_data_is_refused() {
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();
    let mut effect = EVERYTHING;
    // SAFETY: the target is alive and `effect` is valid for the calls. A
    // missing data object is what this test is about.
    unsafe {
        let nothing = None::<&IDataObject>;
        target
            .DragEnter(nothing, MK_LBUTTON, at(0, 0), &mut effect)
            .unwrap();
        assert_eq!(effect, DROPEFFECT_NONE);
        effect = EVERYTHING;
        target
            .Drop(nothing, MK_LBUTTON, at(0, 0), &mut effect)
            .unwrap();
        assert_eq!(effect, DROPEFFECT_NONE);
    }
    assert_eq!(recorder.take(), []);
}

#[test]
fn a_drag_that_goes_elsewhere_is_reported_once() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();

    leave(&target);
    assert_eq!(recorder.take(), []);

    enter(&target, &data, at(0, 0), EVERYTHING);
    leave(&target);
    leave(&target);
    let events = recorder.take();
    assert_eq!(events.len(), 2);
    assert_eq!(events[1], DropEvent::Leave);
}

#[test]
fn a_drop_that_cannot_be_read_ends_the_drag_for_the_owner() {
    let data = FileData::empty();
    put_text(&data, "something");
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();
    enter(&target, &data, at(0, 0), EVERYTHING);
    recorder.take();

    // By the time of the drop there is no text left to take.
    put_text(&data, "");
    assert_eq!(
        let_go(&target, &data, at(0, 0), EVERYTHING),
        DROPEFFECT_NONE
    );
    assert_eq!(recorder.take(), [DropEvent::Leave]);
}

#[test]
fn a_missing_place_for_the_answer_is_an_error() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let recorder = Recorder::new(Feedback::Copy);
    let target = recorder.target();
    // SAFETY: both objects are alive. The null pointer is what this test
    // is about; the target must not write through it.
    let codes = unsafe {
        let none = std::ptr::null_mut();
        [
            target
                .DragEnter(&data, MK_LBUTTON, at(0, 0), none)
                .unwrap_err()
                .code(),
            target
                .DragOver(MK_LBUTTON, at(0, 0), none)
                .unwrap_err()
                .code(),
            target
                .Drop(&data, MK_LBUTTON, at(0, 0), none)
                .unwrap_err()
                .code(),
        ]
    };
    assert_eq!(codes, [E_POINTER; 3]);
    assert_eq!(recorder.take(), []);
}

#[test]
fn no_reference_stays_behind_after_a_drag() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let recorder = Recorder::new(Feedback::Copy);
    assert!(!recorder.is_held());
    let target = recorder.target();
    assert!(recorder.is_held());
    assert_eq!(references(&target), 1);
    assert_eq!(references(&data), 1);

    enter(&target, &data, at(0, 0), EVERYTHING);
    assert_eq!(references(&data), 1);
    over(&target, at(0, 0), EVERYTHING);
    let_go(&target, &data, at(0, 0), EVERYTHING);
    enter(&target, &data, at(0, 0), EVERYTHING);
    leave(&target);
    assert_eq!(references(&data), 1);
    assert_eq!(references(&target), 1);

    // A second pointer to the target keeps it, and its handler, alive.
    let second = target.clone();
    assert_eq!(references(&target), 2);
    drop(target);
    assert!(recorder.is_held());
    drop(second);
    assert!(!recorder.is_held());
}

#[test]
fn a_handler_that_is_called_while_it_runs_gets_a_refusal() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let own_target: Rc<RefCell<Option<IDropTarget>>> = Rc::default();
    let inner_answers: Rc<RefCell<Vec<DROPEFFECT>>> = Rc::default();
    let (reach, answers) = (Rc::clone(&own_target), Rc::clone(&inner_answers));
    let handler = move |event| {
        if let (DropEvent::Over { .. }, Some(target)) = (event, reach.borrow().as_ref()) {
            answers
                .borrow_mut()
                .push(over(target, at(5, 5), EVERYTHING));
        }
        Feedback::Copy
    };
    let target = Target::create(Box::new(handler), None);
    *own_target.borrow_mut() = Some(target.clone());

    enter(&target, &data, at(0, 0), EVERYTHING);
    assert_eq!(over(&target, at(1, 1), EVERYTHING), DROPEFFECT_COPY);
    assert_eq!(*inner_answers.borrow(), [DROPEFFECT_NONE]);

    // The handler holds the target that holds the handler. Taking the
    // pointer back lets both go.
    own_target.borrow_mut().take();
    assert_eq!(references(&target), 1);
}

/// Lets a test take a COM pointer to another thread, which the types
/// rightly do not allow by themselves.
struct Smuggled(IDropTarget);
// SAFETY: this is the mistake the test is about. The target answers a
// call from the wrong thread without touching its state, and the pointer
// comes back to its own thread before it is dropped.
unsafe impl Send for Smuggled {}

#[test]
fn a_call_from_another_thread_is_turned_down() {
    let data = FileData::offering(&files(&["a.png"])).unwrap();
    let recorder = Recorder::new(Feedback::Copy);
    let smuggled = Smuggled(recorder.target());
    enter(&smuggled.0, &data, at(0, 0), EVERYTHING);
    recorder.take();

    let (smuggled, codes) = thread::spawn(move || {
        let smuggled = smuggled;
        let mut effect = EVERYTHING;
        // SAFETY: the target is alive and `effect` is valid for the calls.
        let codes = unsafe {
            [
                smuggled
                    .0
                    .DragOver(MK_LBUTTON, at(0, 0), &mut effect)
                    .unwrap_err()
                    .code(),
                smuggled.0.DragLeave().unwrap_err().code(),
            ]
        };
        (smuggled, codes)
    })
    .join()
    .unwrap();
    assert_eq!(codes, [RPC_E_WRONG_THREAD; 2]);
    assert_eq!(recorder.take(), []);

    // On its own thread the drag goes on as if nothing happened.
    assert_eq!(over(&smuggled.0, at(0, 0), EVERYTHING), DROPEFFECT_COPY);
}

#[test]
fn registering_something_that_is_no_window_fails_and_lets_go_of_the_handler() {
    let recorder = Recorder::new(Feedback::Copy);
    let handler = recorder.handler();
    assert!(recorder.is_held());
    let ole = Ole::initialise().unwrap();
    let refused = DropRegistration::register(HWND::default(), handler, &ole);
    assert_eq!(
        refused.map(drop).unwrap_err().code(),
        DRAGDROP_E_INVALIDHWND
    );
    assert!(!recorder.is_held());
}
