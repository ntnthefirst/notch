//! Driving another program through its automation objects, by name.
//!
//! Office has no interfaces that a program outside it can be built
//! against for every version, so its objects are reached the way a script
//! reaches them: each property and method is looked up by name at the
//! moment it is used (`IDispatch`).

use std::iter::once;
use std::mem::ManuallyDrop;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    DISP_E_EXCEPTION, RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER,
};
use windows::Win32::System::Com::{
    CLSCTX, CLSCTX_LOCAL_SERVER, CoCreateInstance, DISPATCH_FLAGS, DISPATCH_METHOD,
    DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO, IDispatch,
};
use windows::Win32::System::Variant::{VAR_CHANGE_FLAGS, VT_UNKNOWN, VariantChangeType};
use windows::core::{Error, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, Result, VARIANT};

use crate::theme::convert::{OFFICE_CALL_PATIENCE, OFFICE_POLL};

#[cfg(test)]
mod tests;

/// The id every object uses for the value a property is set to
/// (`DISPID_PROPERTYPUT`).
const NEW_VALUE: i32 = -3;

/// Names and values are given the way they are written in English,
/// whatever language Office shows. Old versions of Excel refuse calls
/// that say anything else.
const ENGLISH: u32 = 0x0409;

/// The range in which a program numbers its own failures.
const OWN_FAILURES: u32 = 0x800a_0000;

/// How a program that is busy or shows a question turns a call away,
/// without having looked at it.
pub const TURNED_AWAY: [HRESULT; 2] = [RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER];

/// An object of another program. It lives on the thread that got it.
pub struct Object(IDispatch);

impl Object {
    /// Starts the program that is registered for this class as a
    /// process of its own, and returns its main object.
    pub fn start(class: &GUID) -> Result<Self> {
        Self::create(class, CLSCTX_LOCAL_SERVER)
    }

    fn create(class: &GUID, context: CLSCTX) -> Result<Self> {
        // SAFETY: the class id is valid for the call, and the object that
        // comes back is owned by the value returned here.
        unsafe { CoCreateInstance(class, None, context) }.map(Self)
    }

    /// The main object of a program that runs already.
    pub fn running(program: &IUnknown) -> Result<Self> {
        program.cast().map(Self)
    }

    /// An object that is played by a test.
    #[cfg(test)]
    pub fn played(object: IDispatch) -> Self {
        Self(object)
    }

    /// Reads a property.
    pub fn get(&self, name: &str) -> Result<VARIANT> {
        // Some properties are methods underneath; a script asks for both.
        let either = DISPATCH_FLAGS(DISPATCH_PROPERTYGET.0 | DISPATCH_METHOD.0);
        let ids = self.ids(&[name])?;
        self.invoke(ids[0], either, &mut [], &mut [])
    }

    /// Reads a property that is an object itself.
    pub fn child(&self, name: &str) -> Result<Self> {
        object(&self.get(name)?)
    }

    /// Sets a property.
    pub fn set(&self, name: &str, value: impl Into<VARIANT>) -> Result<()> {
        let ids = self.ids(&[name])?;
        let (mut values, mut names) = ([value.into()], [NEW_VALUE]);
        self.invoke(ids[0], DISPATCH_PROPERTYPUT, &mut values, &mut names)
            .map(drop)
    }

    /// Calls a method with arguments given by name, in any order. What
    /// is not named keeps the value the program gives it.
    pub fn call(&self, name: &str, arguments: Vec<(&str, VARIANT)>) -> Result<VARIANT> {
        let (names, mut values): (Vec<&str>, Vec<VARIANT>) = arguments.into_iter().unzip();
        let all: Vec<&str> = once(name).chain(names).collect();
        // The ids of the arguments hold for this one method only.
        let mut ids = self.ids(&all)?;
        self.invoke(ids[0], DISPATCH_METHOD, &mut values, &mut ids[1..])
    }

    /// Calls a method and takes the object it returns.
    pub fn call_for_object(&self, name: &str, arguments: Vec<(&str, VARIANT)>) -> Result<Self> {
        object(&self.call(name, arguments)?)
    }

    /// The ids of a member and, after it, of arguments of that member.
    fn ids(&self, names: &[&str]) -> Result<Vec<i32>> {
        let wide: Vec<HSTRING> = names.iter().map(|name| HSTRING::from(*name)).collect();
        let pointers: Vec<PCWSTR> = wide.iter().map(|name| PCWSTR(name.as_ptr())).collect();
        let mut ids = vec![0_i32; pointers.len()];
        // SAFETY: both arrays hold as many entries as the call is told,
        // and every name is a null-terminated string that outlives it.
        patiently(OFFICE_CALL_PATIENCE, || unsafe {
            self.0.GetIDsOfNames(
                &GUID::zeroed(),
                pointers.as_ptr(),
                pointers.len() as u32,
                ENGLISH,
                ids.as_mut_ptr(),
            )
        })?;
        Ok(ids)
    }

    /// Calls the member with this id. `names` holds the ids of the
    /// arguments, one for each of `values` and in the same order.
    fn invoke(
        &self,
        member: i32,
        flags: DISPATCH_FLAGS,
        values: &mut [VARIANT],
        names: &mut [i32],
    ) -> Result<VARIANT> {
        let arguments = DISPPARAMS {
            rgvarg: values.as_mut_ptr(),
            rgdispidNamedArgs: names.as_mut_ptr(),
            cArgs: values.len() as u32,
            cNamedArgs: names.len() as u32,
        };
        let mut result = VARIANT::default();
        let mut thrown = EXCEPINFO::default();
        // SAFETY: the arguments point into slices that outlive the call
        // and whose lengths are the counts given. The result and the
        // failure record are valid for writing.
        let called = patiently(OFFICE_CALL_PATIENCE, || unsafe {
            self.0.Invoke(
                member,
                &GUID::zeroed(),
                ENGLISH,
                flags,
                &arguments,
                Some(&mut result),
                Some(&mut thrown),
                None,
            )
        });
        match called {
            Ok(()) => Ok(result),
            Err(error) if error.code() == DISP_E_EXCEPTION => {
                Err(Error::from_hresult(own_code(thrown)))
            }
            Err(error) => Err(error),
        }
    }
}

/// Makes a call until the program takes it. One that is still starting or
/// busy for a moment turns calls away. It did nothing with them then, so
/// the same call can be made again.
fn patiently<T>(limit: Duration, mut call: impl FnMut() -> Result<T>) -> Result<T> {
    let end = Instant::now() + limit;
    loop {
        match call() {
            Err(error) if TURNED_AWAY.contains(&error.code()) && Instant::now() < end => {
                thread::sleep(OFFICE_POLL);
            }
            outcome => return outcome,
        }
    }
}

/// The code a program gives for a failure of its own, such as "the
/// password is wrong". Frees what came with the failure.
fn own_code(mut thrown: EXCEPINFO) -> HRESULT {
    if let Some(fill_in) = thrown.pfnDeferredFillIn {
        // SAFETY: the program asked to be called for the details, with
        // the record it handed over, which is valid for writing.
        let _ = unsafe { fill_in(&mut thrown) };
    }
    // SAFETY: the three texts were handed over with the record, are
    // freed only here and are not used after.
    unsafe {
        ManuallyDrop::drop(&mut thrown.bstrSource);
        ManuallyDrop::drop(&mut thrown.bstrDescription);
        ManuallyDrop::drop(&mut thrown.bstrHelpFile);
    }
    code_of(thrown.scode, thrown.wCode)
}

/// A failure is numbered in full or, by old programs, with a short
/// number that belongs in the range of the program's own failures.
fn code_of(full: i32, short: u16) -> HRESULT {
    if full != 0 {
        HRESULT(full)
    } else {
        HRESULT((OWN_FAILURES | u32::from(short)) as i32)
    }
}

/// The object in a value. An empty value, which is how a program says
/// "nothing", is an error.
fn object(value: &VARIANT) -> Result<Object> {
    let mut unknown = VARIANT::default();
    // SAFETY: both values are valid, and the source is only read.
    unsafe { VariantChangeType(&mut unknown, value, VAR_CHANGE_FLAGS(0), VT_UNKNOWN) }?;
    IUnknown::try_from(&unknown)?.cast().map(Object)
}
