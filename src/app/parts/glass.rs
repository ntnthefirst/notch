//! What draws the panel on the screen: as glass over what lies behind it,
//! or solid where that cannot be or is not wanted. [`crate::look`] has the
//! rule. This is not a part like the others: it lends nothing and carries
//! nothing out. It is what the run loop starts the panel with.

use std::rc::Rc;

use crate::look::{Chooser, Facts};
use crate::panel::glass::GlassPresenter;
use crate::panel::presenter::Presenter;
use crate::platform::look_facts;
use crate::render::Result;
use crate::settings::appearance::Surface;

/// What draws the panel, and what it goes by.
pub struct Glass {
    pub presenter: Box<dyn Presenter>,
    /// Shared with the presenter, which tells it when glass fails, and
    /// with the stage, which takes the colours of the pages from it.
    pub chooser: Rc<Chooser>,
    /// Reads what the look depends on, which a test makes up.
    pub facts: Box<dyn Fn() -> Facts>,
}

impl Glass {
    /// Goes by how this PC is set up.
    pub fn system() -> Result<Self> {
        Self::by(look_facts::read)
    }

    /// Goes by what `facts` says. It is solid until that is asked, which
    /// [`Watch`](crate::look::Watch) does as it starts.
    pub fn by(facts: impl Fn() -> Facts + 'static) -> Result<Self> {
        let chooser = Rc::new(Chooser::new(Surface::Automatic, Facts::UNKNOWN));
        Ok(Self {
            presenter: Box::new(GlassPresenter::new(Rc::clone(&chooser))?),
            chooser,
            facts: Box::new(facts),
        })
    }
}
