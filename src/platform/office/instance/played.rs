//! A program of Office that is played by a script, behind the same
//! automation calls the real one answers (`IDispatch`). It writes down
//! what it is told and fails where the test asks for it. No program is
//! started for it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows::Win32::Foundation::{DISP_E_MEMBERNOTFOUND, E_NOTIMPL};
use windows::Win32::System::Com::{
    DISPATCH_FLAGS, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO, IDispatch, IDispatch_Impl,
    ITypeInfo,
};
use windows::core::{GUID, HRESULT, IUnknown, Interface, PCWSTR, Result, VARIANT, implement};

use crate::platform::dispatch::Object;

/// How the program was set when it was found.
pub const ALERTS_FOUND: i32 = 2;
pub const MACROS_FOUND: i32 = 1;

/// What the program was told and how it is doing.
#[derive(Default)]
pub struct Script {
    log: RefCell<Vec<String>>,
    /// How many documents it has open.
    pub open: Cell<i32>,
    /// The members that fail, with the code and how often.
    faults: RefCell<Vec<(&'static str, HRESULT, u32)>>,
    /// The members that have this value.
    values: RefCell<Vec<(&'static str, VARIANT)>>,
}

impl Script {
    /// A program that already has this many documents open.
    pub fn with_open(open: i32) -> Rc<Self> {
        let script = Self::default();
        script.open.set(open);
        Rc::new(script)
    }

    /// Lets this member fail this often.
    pub fn fail(self: &Rc<Self>, member: &'static str, code: HRESULT, times: u32) -> Rc<Self> {
        self.faults.borrow_mut().push((member, code, times));
        Rc::clone(self)
    }

    /// Gives this member a value.
    pub fn give(self: &Rc<Self>, member: &'static str, value: VARIANT) -> Rc<Self> {
        self.values.borrow_mut().push((member, value));
        Rc::clone(self)
    }

    pub fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }

    /// The main object of the program.
    pub fn app(self: &Rc<Self>) -> Object {
        Object::played(Part::of(self, ""))
    }

    fn fault(&self, member: &str) -> Result<()> {
        let mut faults = self.faults.borrow_mut();
        for (failing, code, times) in faults.iter_mut() {
            if *failing == member && *times > 0 {
                *times -= 1;
                return Err((*code).into());
            }
        }
        Ok(())
    }
}

/// One object of the program: the program itself, its collection of
/// documents, or a document.
#[implement(IDispatch)]
struct Part {
    script: Rc<Script>,
    /// What the log puts in front of its members.
    name: &'static str,
    /// The names that were asked for. The id of one is its place here,
    /// counted from one.
    names: RefCell<Vec<String>>,
}

impl Part {
    fn of(script: &Rc<Script>, name: &'static str) -> IDispatch {
        Self {
            script: Rc::clone(script),
            name,
            names: RefCell::default(),
        }
        .into()
    }

    fn value(script: &Rc<Script>, name: &'static str) -> Result<VARIANT> {
        Ok(Self::of(script, name).cast::<IUnknown>()?.into())
    }

    fn name_of(&self, id: i32) -> Option<String> {
        let place = usize::try_from(id).ok()?.checked_sub(1)?;
        self.names.borrow().get(place).cloned()
    }

    fn answer(&self, member: &str, arguments: &[(String, String)], put: bool) -> Result<VARIANT> {
        let script = &self.script;
        script.fault(member)?;
        let note = |line: String| script.log.borrow_mut().push(format!("{}{line}", self.name));
        if put {
            note(format!("{member} = {}", arguments[0].1));
            return Ok(VARIANT::default());
        }
        let values = script.values.borrow();
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == member) {
            return Ok(value.clone());
        }
        match member {
            "ActiveDocument" | "ActiveWorkbook" | "ActivePresentation" => {
                return Self::value(script, "front.");
            }
            "Documents" | "Workbooks" | "Presentations" => return Self::value(script, "open."),
            "Count" => return Ok(script.open.get().into()),
            "DisplayAlerts" => return Ok(ALERTS_FOUND.into()),
            "AutomationSecurity" => return Ok(MACROS_FOUND.into()),
            _ => {}
        }
        let told: Vec<String> = arguments
            .iter()
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        note(format!("{member}({})", told.join(", ")));
        match member {
            "Open" => {
                script.open.set(script.open.get() + 1);
                Self::value(script, "document.")
            }
            "Close" => {
                script.open.set(script.open.get() - 1);
                Ok(VARIANT::default())
            }
            _ => Ok(VARIANT::default()),
        }
    }
}

impl IDispatch_Impl for Part_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }

    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        Err(E_NOTIMPL.into())
    }

    fn GetIDsOfNames(
        &self,
        _: *const GUID,
        names: *const PCWSTR,
        count: u32,
        _: u32,
        ids: *mut i32,
    ) -> Result<()> {
        let mut known = self.names.borrow_mut();
        for place in 0..count as usize {
            // SAFETY: the caller hands over this many names and room for
            // as many ids, and every name is null-terminated.
            unsafe {
                known.push((*names.add(place)).to_string()?);
                *ids.add(place) = known.len() as i32;
            }
        }
        Ok(())
    }

    fn Invoke(
        &self,
        member: i32,
        _: *const GUID,
        _: u32,
        flags: DISPATCH_FLAGS,
        given: *const DISPPARAMS,
        result: *mut VARIANT,
        _: *mut EXCEPINFO,
        _: *mut u32,
    ) -> Result<()> {
        // SAFETY: the caller hands over valid arguments: as many values
        // and as many ids of their names as it says.
        let arguments: Vec<(String, String)> = unsafe {
            let given = &*given;
            assert_eq!(given.cArgs, given.cNamedArgs, "arguments go by name");
            (0..given.cArgs as usize)
                .map(|place| {
                    let name = self.name_of(*given.rgdispidNamedArgs.add(place));
                    (
                        name.unwrap_or_default(),
                        (*given.rgvarg.add(place)).to_string(),
                    )
                })
                .collect()
        };
        let member = self.name_of(member).ok_or(DISP_E_MEMBERNOTFOUND)?;
        let answer = self.answer(&member, &arguments, flags == DISPATCH_PROPERTYPUT)?;
        // SAFETY: the caller hands over room for the result, which holds
        // a valid value already.
        unsafe { *result = answer };
        Ok(())
    }
}
