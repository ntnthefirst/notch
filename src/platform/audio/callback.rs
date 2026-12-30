//! A COM object written out by hand: just enough of one for Windows to
//! call back into this app.
//!
//! The `windows` crate can generate such objects, but only with a second
//! crate as a direct dependency. Two small callbacks do not justify one.

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering, fence};

use windows::Win32::Foundation::{E_FAIL, E_NOINTERFACE, E_POINTER, S_OK};
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface};

/// Set for good once something of the app panicked inside a call from
/// Windows. What listens can then not be trusted any more, and sound
/// counts as not available.
pub type Broken = Arc<AtomicBool>;

/// Does the work of a call from Windows. A panic stops here: it must
/// never travel on into the code that called. After one, nothing is done
/// for any later call either. A build that aborts on a panic ends before
/// there is anything to catch.
pub(super) fn at_the_border(broken: &AtomicBool, work: impl FnOnce()) -> HRESULT {
    if broken.load(Ordering::Relaxed) {
        return E_FAIL;
    }
    // Nothing the work touched is used again after a panic.
    if catch_unwind(AssertUnwindSafe(work)).is_ok() {
        S_OK
    } else {
        broken.store(true, Ordering::Relaxed);
        E_FAIL
    }
}

/// The object Windows holds: a pointer to its vtable first, as COM lays
/// every object out, then what this app keeps with it.
#[repr(C)]
pub(super) struct Callback<V: 'static, S> {
    /// Read by Windows only, through its pointer to the object.
    vtable: &'static V,
    references: AtomicU32,
    /// The one interface this object answers to, besides `IUnknown`.
    interface: GUID,
    state: S,
}

impl<V: 'static, S: Send + Sync + 'static> Callback<V, S> {
    /// The first three entries of every vtable for this object.
    pub(super) const UNKNOWN: IUnknown_Vtbl = IUnknown_Vtbl {
        QueryInterface: Self::query_interface,
        AddRef: Self::add_ref,
        Release: Self::release,
    };

    /// Makes the object and hands out the first reference to it. `state`
    /// lives until the last reference is given back.
    pub(super) fn create<I: Interface<Vtable = V>>(vtable: &'static V, state: S) -> I {
        let object = Box::new(Self {
            vtable,
            references: AtomicU32::new(1),
            interface: I::IID,
            state,
        });
        // SAFETY: the object starts with a pointer to a vtable of `I`,
        // which is all a COM interface pointer is. Its one reference
        // goes to the returned value, which gives it back through
        // `release`.
        unsafe { I::from_raw(Box::into_raw(object).cast()) }
    }

    /// What was put in at [`Self::create`].
    ///
    /// # Safety
    /// `this` must be the pointer that a method in this object's vtable
    /// was called with, and the reference must not outlive that call.
    pub(super) unsafe fn state<'a>(this: *mut c_void) -> &'a S {
        // SAFETY: by the contract above `this` points to a live object
        // of this type, kept alive by the caller for the whole call.
        unsafe { &(*this.cast::<Self>()).state }
    }

    unsafe extern "system" fn query_interface(
        this: *mut c_void,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT {
        if iid.is_null() || out.is_null() {
            return E_POINTER;
        }
        // SAFETY: COM calls this with its own pointer to a live object
        // and with pointers that are valid when they are not null.
        unsafe {
            let object = &*this.cast::<Self>();
            if *iid == IUnknown::IID || *iid == object.interface {
                object.references.fetch_add(1, Ordering::Relaxed);
                *out = this;
                S_OK
            } else {
                *out = std::ptr::null_mut();
                E_NOINTERFACE
            }
        }
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: COM calls this with its own pointer to a live object.
        let object = unsafe { &*this.cast::<Self>() };
        object.references.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: COM calls this with its own pointer to a live object.
        let object = unsafe { &*this.cast::<Self>() };
        let left = object.references.fetch_sub(1, Ordering::Release) - 1;
        if left == 0 {
            // Everything other threads did with the object is seen here
            // before it goes.
            fence(Ordering::Acquire);
            // SAFETY: that was the last reference, so nothing else can
            // reach the object, and it came from `Box::new` in `create`.
            drop(unsafe { Box::from_raw(this.cast::<Self>()) });
        }
        left
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use windows::Win32::Media::Audio::Endpoints::{
        IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Vtbl,
    };
    use windows::Win32::Media::Audio::{AUDIO_VOLUME_NOTIFICATION_DATA, IMMNotificationClient};

    use super::*;

    type Counted = Callback<IAudioEndpointVolumeCallback_Vtbl, Arc<()>>;

    static VTABLE: IAudioEndpointVolumeCallback_Vtbl = IAudioEndpointVolumeCallback_Vtbl {
        base__: Counted::UNKNOWN,
        OnNotify: on_notify,
    };

    unsafe extern "system" fn on_notify(
        this: *mut c_void,
        _data: *mut AUDIO_VOLUME_NOTIFICATION_DATA,
    ) -> HRESULT {
        // SAFETY: called through the vtable of an object made below.
        let state = unsafe { Counted::state(this) };
        // Answers with the number of holders of the state, so the test
        // can see that the call reached this very object.
        HRESULT(Arc::strong_count(state) as i32)
    }

    fn object(state: &Arc<()>) -> IAudioEndpointVolumeCallback {
        Counted::create(&VTABLE, Arc::clone(state))
    }

    #[test]
    fn the_state_lives_until_the_last_reference_is_given_back() {
        let state = Arc::new(());
        let first = object(&state);
        assert_eq!(Arc::strong_count(&state), 2);
        let second = first.clone();
        let third: IUnknown = first.cast().unwrap();
        drop(first);
        drop(second);
        assert_eq!(Arc::strong_count(&state), 2);
        drop(third);
        assert_eq!(Arc::strong_count(&state), 1);
    }

    #[test]
    fn it_answers_to_its_own_interface_and_no_other() {
        let state = Arc::new(());
        let callback = object(&state);
        let unknown: IUnknown = callback.cast().unwrap();
        let back: IAudioEndpointVolumeCallback = unknown.cast().unwrap();
        assert_eq!(back, callback);
        let other = callback.cast::<IMMNotificationClient>();
        assert_eq!(other.unwrap_err().code(), E_NOINTERFACE);
    }

    #[test]
    fn a_call_reaches_the_object_it_was_made_on() {
        let state = Arc::new(());
        let callback = object(&state);
        let vtable = Interface::vtable(&callback);
        // SAFETY: the method is called the way Windows calls it: through
        // the vtable, with the object's own pointer. It ignores the data.
        let answer = unsafe { (vtable.OnNotify)(callback.as_raw(), std::ptr::null_mut()) };
        assert_eq!(answer, HRESULT(2));
    }

    #[test]
    fn references_are_counted_from_any_thread() {
        let state = Arc::new(());
        let callback = object(&state);
        let raw = callback.as_raw() as usize;
        let threads: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(move || {
                    for _ in 0..1_000 {
                        // SAFETY: `callback` outlives the threads, which
                        // give back every reference they take.
                        unsafe {
                            Counted::add_ref(raw as *mut c_void);
                            Counted::release(raw as *mut c_void);
                        }
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(Arc::strong_count(&state), 2);
        drop(callback);
        assert_eq!(Arc::strong_count(&state), 1);
    }
}
