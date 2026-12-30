//! What lies behind the panel, blurred, in a window of its own right below
//! that of the panel.
//!
//! The window manager makes the blur and draws it: no picture of the
//! desktop reaches this process. The window has no surface to draw on. It
//! holds one visual of `Windows.UI.Composition`, painted with the host
//! backdrop brush and cut to a rounded rectangle.
//!
//! It is a second window because the panel is a layered one that hands
//! Windows a finished picture. That is what lets clicks through where the
//! picture is empty, and such a window has no room for a visual below its
//! picture. This window is never there for the mouse at all: a layered
//! window that is transparent in the sense of `WS_EX_TRANSPARENT` passes
//! every click and drag on, also to other programs.

use std::rc::Rc;

use windows::Foundation::Numerics::Vector2;
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDNEXT, GetWindow, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetLayeredWindowAttributes, SetWindowPos, WINDOW_EX_STYLE, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows::core::{Interface, Result};

use super::com;
use super::px::PxRect;
use super::window::{self, Class, Handler, Message, Window, WindowId};

/// The class of the window, followed by the number of the panel, so two
/// panels of one process each have their own.
const CLASS: &str = "Notch.Backdrop";

/// Floats like the panel without ever becoming the active window. The mouse
/// never finds it, and it has no surface: the window manager fills it.
const STYLE: WINDOW_EX_STYLE = WINDOW_EX_STYLE(
    WS_EX_LAYERED.0
        | WS_EX_TRANSPARENT.0
        | WS_EX_NOREDIRECTIONBITMAP.0
        | WS_EX_TOPMOST.0
        | WS_EX_TOOLWINDOW.0
        | WS_EX_NOACTIVATE.0,
);

/// The part of the window that shows the blur, in pixels from its top-left
/// corner. The rest of the window is not there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// Radius of the four corners.
    pub corner: f32,
}

/// Lets the compositor work on this thread, which has to run a message
/// loop. Kept for as long as backdrops are made: a thread can only have
/// one, and ending it takes a while.
pub struct Queue {
    /// Nothing when the thread had one already, which is not ours to end.
    own: Option<DispatcherQueueController>,
}

impl Queue {
    pub fn for_this_thread() -> Result<Self> {
        com::stay_loaded()?;
        if DispatcherQueue::GetForCurrentThread().is_ok() {
            return Ok(Self { own: None });
        }
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            // The thread takes part in COM already, or does not want to.
            apartmentType: DQTAT_COM_NONE,
        };
        // SAFETY: the options are plain values and say their own size.
        let own = unsafe { CreateDispatcherQueueController(options) }?;
        Ok(Self { own: Some(own) })
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        if let Some(own) = &self.own {
            // Runs out by itself; there is nothing to wait for.
            let _ = own.ShutdownQueueAsync();
        }
    }
}

/// The window takes no part in anything.
struct Silent;

impl Handler for Silent {
    fn message(&self, _: WindowId, _: Message) -> Option<isize> {
        None
    }
}

/// The blurred picture and its window. All of it goes on drop.
pub struct Backdrop {
    // Declared in the order they have to go: the visuals, what binds them
    // to the window, what made them, and last the window itself.
    shape: CompositionRoundedRectangleGeometry,
    visual: SpriteVisual,
    target: DesktopWindowTarget,
    compositor: Compositor,
    window: Window,
    panel: WindowId,
    /// Where the window is, once it is on screen.
    shown_at: Option<PxRect>,
    pane: Option<Pane>,
}

impl Backdrop {
    /// Prepares a backdrop for `panel`, a window of this thread. It is
    /// hidden until [`Backdrop::show`].
    pub fn new(_: &Queue, panel: WindowId) -> Result<Self> {
        let class = Class::register(&format!("{CLASS}.{:x}", panel.raw()))?;
        let window = Window::create(class, Rc::new(Silent), STYLE, HWND::default())?;
        prepare(window.id().hwnd())?;
        let compositor = Compositor::new()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // SAFETY: the window was just made by this thread and outlives the
        // target, which is let go of first.
        let target = unsafe { interop.CreateDesktopWindowTarget(window.id().hwnd(), false) }?;
        let visual = compositor.CreateSpriteVisual()?;
        visual.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
        let shape = compositor.CreateRoundedRectangleGeometry()?;
        visual.SetClip(&compositor.CreateGeometricClipWithGeometry(&shape)?)?;
        target.SetRoot(&visual)?;
        Ok(Self {
            shape,
            visual,
            target,
            compositor,
            window,
            panel,
            shown_at: None,
            pane: None,
        })
    }

    pub fn window(&self) -> WindowId {
        self.window.id()
    }

    /// Shows the blur in `pane` of the window, which lies at `at` on the
    /// desktop, right below the panel.
    pub fn show(&mut self, at: PxRect, pane: Pane) -> Result<()> {
        if self.pane != Some(pane) {
            // Not known until all of it took: half a change is made again.
            self.pane = None;
            self.shape.SetOffset(vector(pane.left, pane.top))?;
            self.shape.SetSize(vector(pane.width, pane.height))?;
            self.shape
                .SetCornerRadius(vector(pane.corner, pane.corner))?;
            self.pane = Some(pane);
        }
        if self.shown_at != Some(at) {
            self.shown_at = None;
            let size = vector(at.width() as f32, at.height() as f32);
            self.visual.SetSize(size)?;
            self.place(at)?;
            self.shown_at = Some(at);
        } else if !self.lies_below_the_panel() {
            self.place(at)?;
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        if self.shown_at.take().is_some() {
            window::hide(self.window.id());
        }
    }

    fn lies_below_the_panel(&self) -> bool {
        // SAFETY: the call checks the window itself.
        let next = unsafe { GetWindow(self.panel.hwnd(), GW_HWNDNEXT) };
        next.is_ok_and(|next| next == self.window.id().hwnd())
    }

    /// Moves the window right below the panel and shows it. Neither moves
    /// nor sizes it when it is there already, which costs a frame less.
    fn place(&self, at: PxRect) -> Result<()> {
        let mut flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        if self.shown_at == Some(at) {
            flags |= SWP_NOMOVE | SWP_NOSIZE;
        }
        // SAFETY: the call checks both windows itself and takes plain
        // numbers.
        unsafe {
            SetWindowPos(
                self.window.id().hwnd(),
                self.panel.hwnd(),
                at.left,
                at.top,
                at.width(),
                at.height(),
                flags,
            )
        }
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        // Closed by hand: letting go would leave it to the compositor when
        // to give back what it holds in the window manager.
        let _ = self.target.Close();
        let _ = self.compositor.Close();
    }
}

fn vector(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

/// Makes the new window one that shows, and that may see what lies behind
/// it.
fn prepare(window: HWND) -> Result<()> {
    let yes = BOOL::from(true);
    // SAFETY: both calls check the window. The second reads a number of the
    // size that is given, from a local that outlives it.
    unsafe {
        // A layered window shows nothing until it was told how opaque it
        // is.
        SetLayeredWindowAttributes(window, COLORREF(0), u8::MAX, LWA_ALPHA)?;
        DwmSetWindowAttribute(
            window,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            (&raw const yes).cast(),
            size_of::<BOOL>() as u32,
        )
    }
}
