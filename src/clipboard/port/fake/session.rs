//! What a subscription and an open clipboard of the fake do.

use super::*;

pub(super) struct Listening(pub(super) FakePort);

impl Subscription for Listening {}

impl Drop for Listening {
    fn drop(&mut self) {
        let mut state = self.0.state.borrow_mut();
        state.listeners = state.listeners.saturating_sub(1);
        state.events.push(Event::Unsubscribed);
    }
}

pub(super) struct Open(pub(super) FakePort);

impl Open {
    /// Notes a read of content and gives the error the script planned
    /// for it.
    fn read(&self, event: Event) -> Result<(), ReadError> {
        self.0.log(event);
        self.0.state.borrow().clip.read_error.map_or(Ok(()), Err)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut state = self.0.state.borrow_mut();
        state.open = false;
        state.events.push(Event::Closed);
    }
}

impl Session for Open {
    fn glance(&mut self) -> Result<Glance, ReadError> {
        self.0.log(Event::Glanced);
        let state = self.0.state.borrow();
        if let Some(error) = state.clip.glance_error {
            return Err(error);
        }
        Ok(Glance {
            sequence: state.number(),
            signals: state.clip.signals,
            own: state.own,
            holds: Holds {
                files: state.clip.files.is_some(),
                text: state.clip.text.is_some(),
                picture: state.clip.picture.is_some(),
            },
        })
    }

    fn source_app(&mut self) -> Option<String> {
        self.0.state.borrow().clip.source_app.clone()
    }

    fn files(&mut self, _: &Permit, _: &ReadLimits) -> Result<Vec<PathBuf>, ReadError> {
        self.read(Event::ReadFiles)?;
        let files = self.0.state.borrow().clip.files.clone();
        files.ok_or(ReadError::Unreadable)
    }

    fn text(&mut self, _: &Permit, _: &ReadLimits) -> Result<CopiedText, ReadError> {
        self.read(Event::ReadText)?;
        let state = self.0.state.borrow();
        let plain = state.clip.text.clone().ok_or(ReadError::Unreadable)?;
        Ok(CopiedText {
            plain,
            rich: state.clip.rich.clone(),
        })
    }

    fn picture(&mut self, _: &Permit, _: &ReadLimits) -> Result<Undeveloped, ReadError> {
        self.read(Event::ReadPicture)?;
        let mut state = self.0.state.borrow_mut();
        let picture = state.clip.picture.clone().ok_or(ReadError::Unreadable)?;
        let bytes = picture.png.clone();
        let planned = state.clip.develop_error.map_or(Ok(picture), Err);
        state.developing = Some(planned);
        Ok(Undeveloped {
            form: PictureForm::Png,
            bytes,
        })
    }
}
