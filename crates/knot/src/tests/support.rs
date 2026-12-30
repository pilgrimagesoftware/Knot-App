//! Opening windows in tests. gpui opens one in a later task, so a test waits
//! for it, and what its build closure makes comes back through a [`Slot`].

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::Task;
use gpui_kit::TestAppContext;
use gpui_kit::WindowHandle;

/// The window `opening` opens, once it has.
#[track_caller]
pub(crate) fn opened<V: 'static>(opening: Task<gpui_kit::Result<WindowHandle<V>>>,
                                 cx: &TestAppContext)
                                 -> WindowHandle<V> {
    cx.foreground_executor()
      .block_test(opening)
      .expect("the test window should open")
}

/// Carries something out of a window's build closure.
pub(crate) struct Slot<T>(Rc<RefCell<Option<T>>>);

impl<T> Slot<T> {
    pub(crate) fn new() -> Self {
        Self(Rc::new(RefCell::new(None)))
    }

    pub(crate) fn set(&self, value: T) {
        self.0.replace(Some(value));
    }

    /// What the closure set; fails if it has not run.
    #[track_caller]
    pub(crate) fn take(&self) -> T {
        self.0
            .take()
            .expect("the window's build closure fills the slot")
    }
}

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}
