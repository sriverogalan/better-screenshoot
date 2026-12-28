//! The mouse over our floating windows while the user is in another app.
//!
//! macOS and the webview only follow the pointer in the window that has the keyboard, and
//! only let the app in front change its shape. The thumbnail, pinned captures, the
//! recording controls and the menu bar panel are used from other apps, so over them nothing
//! reacted and a button looked like any other place.
//!
//! The page is told where the pointer is, and says which shape goes there.

use tauri::{AppHandle, Manager, WebviewWindow};

/// Sent to the page of the window: where the pointer is, or `null` when it leaves.
pub const POINTER_EVENT: &str = "window-pointer";

/// The page says which CSS cursor goes under the pointer.
#[tauri::command]
pub fn set_pointer_shape(window: WebviewWindow, cursor: String) {
    let label = window.label().to_owned();
    let _ = window.run_on_main_thread(move || macos::change_shape(&label, &cursor));
}

/// A window that closes under the pointer never says that the pointer left.
pub fn window_closed(app: &AppHandle, label: &str) {
    let label = label.to_owned();
    let _ = app.run_on_main_thread(move || macos::leave(&label));
}

/// Follows the pointer over the window. Call it once, after creating the window.
pub fn watch(window: &WebviewWindow) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || macos::watch(&target));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Arrow,
    Hand,
    OpenHand,
    ClosedHand,
    Text,
    Cross,
    UpDown,
    LeftRight,
    FallingDiagonal,
    RisingDiagonal,
}

impl Shape {
    fn from_css(cursor: &str) -> Self {
        match cursor {
            "pointer" => Self::Hand,
            "grab" => Self::OpenHand,
            "grabbing" => Self::ClosedHand,
            "text" => Self::Text,
            "crosshair" => Self::Cross,
            "ns-resize" => Self::UpDown,
            "ew-resize" => Self::LeftRight,
            "nwse-resize" => Self::FallingDiagonal,
            "nesw-resize" => Self::RisingDiagonal,
            _ => Self::Arrow,
        }
    }
}

mod macos {
    use std::cell::{Cell, RefCell};
    use std::ffi::{c_char, c_void};
    use std::sync::Once;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{define_class, ffi, msg_send, sel, AnyThread, ClassType, DefinedClass};
    use objc2_app_kit::{
        NSCursor, NSCursorFrameResizeDirections, NSCursorFrameResizePosition, NSEvent,
        NSTrackingArea, NSTrackingAreaOptions, NSWindow,
    };
    use objc2_foundation::{NSNumber, NSObject, NSString};
    use tauri::{Emitter, WebviewWindow};

    use super::*;

    thread_local! {
        /// The window under the pointer and the shape its page asked for. Main thread only.
        static UNDER: RefCell<Option<(String, Retained<NSCursor>)>> = const { RefCell::new(None) };
    }

    struct WatcherIvars {
        app: AppHandle,
        label: String,
        last: Cell<Option<(i32, i32)>>,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and this has no `Drop`.
        #[unsafe(super(NSObject))]
        #[ivars = WatcherIvars]
        struct Watcher;

        impl Watcher {
            #[unsafe(method(mouseEntered:))]
            fn mouse_entered(&self, event: &NSEvent) {
                self.moved(event);
            }

            #[unsafe(method(mouseMoved:))]
            fn mouse_moved(&self, event: &NSEvent) {
                self.moved(event);
            }

            #[unsafe(method(mouseExited:))]
            fn mouse_exited(&self, _event: &NSEvent) {
                let ivars = self.ivars();
                ivars.last.set(None);
                leave(&ivars.label);
                self.tell(None);
            }
        }
    );

    impl Watcher {
        fn moved(&self, event: &NSEvent) {
            let ivars = self.ivars();
            let Some(window) = ivars.app.get_webview_window(&ivars.label) else {
                return;
            };
            let Ok(pointer) = window.ns_window() else {
                return;
            };
            // SAFETY: Tauri hands out its own live NSWindow, and events arrive on the main
            // thread.
            let ns_window = unsafe { &*(pointer as *const NSWindow) };
            let at = event.locationInWindow();
            // The page counts from the top.
            let point = (
                at.x.floor() as i32,
                (ns_window.frame().size.height - at.y).floor() as i32,
            );
            enter(&ivars.label);
            if ivars.last.replace(Some(point)) != Some(point) {
                self.tell(Some(point));
            }
        }

        fn tell(&self, point: Option<(i32, i32)>) {
            let ivars = self.ivars();
            let _ = ivars
                .app
                .emit_to(ivars.label.as_str(), POINTER_EVENT, point);
        }
    }

    /// Keeps the shape on every move: the app in front may have put its own in between.
    fn enter(label: &str) {
        UNDER.with_borrow_mut(|under| match under {
            Some((current, cursor)) if current == label => cursor.set(),
            _ => *under = Some((label.to_owned(), NSCursor::arrowCursor())),
        });
    }

    pub fn leave(label: &str) {
        UNDER.with_borrow_mut(|under| {
            if under.as_ref().is_some_and(|(current, _)| current == label) {
                *under = None;
                NSCursor::arrowCursor().set();
            }
        });
    }

    /// Ignored when the answer comes after the pointer left.
    pub fn change_shape(label: &str, name: &str) {
        UNDER.with_borrow_mut(|under| {
            if let Some((_, cursor)) = under.as_mut().filter(|(current, _)| current == label) {
                *cursor = cursor_for(Shape::from_css(name));
                cursor.set();
            }
        });
    }

    #[allow(deprecated)]
    fn cursor_for(shape: Shape) -> Retained<NSCursor> {
        match shape {
            Shape::Arrow => NSCursor::arrowCursor(),
            Shape::Hand => NSCursor::pointingHandCursor(),
            Shape::OpenHand => NSCursor::openHandCursor(),
            Shape::ClosedHand => NSCursor::closedHandCursor(),
            Shape::Text => NSCursor::IBeamCursor(),
            Shape::Cross => NSCursor::crosshairCursor(),
            Shape::UpDown => NSCursor::resizeUpDownCursor(),
            Shape::LeftRight => NSCursor::resizeLeftRightCursor(),
            Shape::FallingDiagonal => diagonal(NSCursorFrameResizePosition::BottomRight),
            Shape::RisingDiagonal => diagonal(NSCursorFrameResizePosition::BottomLeft),
        }
    }

    /// macOS has these since version 15.
    fn diagonal(position: NSCursorFrameResizePosition) -> Retained<NSCursor> {
        // SAFETY: every class answers this.
        let known: bool = unsafe {
            msg_send![
                NSCursor::class(),
                respondsToSelector: sel!(frameResizeCursorFromPosition:inDirections:)
            ]
        };
        if known {
            NSCursor::frameResizeCursorFromPosition_inDirections(
                position,
                NSCursorFrameResizeDirections::All,
            )
        } else {
            NSCursor::crosshairCursor()
        }
    }

    pub fn watch(window: &WebviewWindow) {
        static WATCHER: u8 = 0;

        allow_cursor_in_background();
        let Ok(pointer) = window.ns_window() else {
            return;
        };
        // SAFETY: as above.
        let ns_window = unsafe { &*(pointer as *const NSWindow) };
        let Some(view) = ns_window.contentView() else {
            return;
        };
        let watcher = Watcher::alloc().set_ivars(WatcherIvars {
            app: window.app_handle().clone(),
            label: window.label().to_owned(),
            last: Cell::new(None),
        });
        // SAFETY: `init` of NSObject. The area does not retain its owner, so the view that
        // has the area keeps the watcher alive for as long as it lives.
        unsafe {
            let watcher: Retained<Watcher> = msg_send![super(watcher), init];
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                view.bounds(),
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::MouseMoved
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&watcher),
                None,
            );
            view.addTrackingArea(&area);
            ffi::objc_setAssociatedObject(
                Retained::as_ptr(&view) as *mut AnyObject,
                (&raw const WATCHER).cast(),
                Retained::as_ptr(&watcher) as *mut AnyObject,
                ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
            );
        }
    }

    /// The window server ignores the cursor of an app that is not in front unless it is told
    /// otherwise, and there is no public call for it. It is looked up by name, so a macOS
    /// without it only loses the shape of the pointer.
    fn allow_cursor_in_background() {
        type MainConnection = unsafe extern "C" fn() -> i32;
        type SetProperty = unsafe extern "C" fn(i32, i32, *const NSString, *const NSNumber) -> i32;
        extern "C" {
            fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        }
        /// `RTLD_DEFAULT`: everything that is already loaded.
        const LOADED: *mut c_void = -2_isize as *mut c_void;
        static ONCE: Once = Once::new();

        ONCE.call_once(|| {
            // SAFETY: the signatures are the ones other apps have used for years. NSString and
            // NSNumber are toll-free bridged with the CFString and CFBoolean it takes.
            let done = unsafe {
                let connection = dlsym(LOADED, c"CGSMainConnectionID".as_ptr());
                let set = dlsym(LOADED, c"CGSSetConnectionProperty".as_ptr());
                if connection.is_null() || set.is_null() {
                    None
                } else {
                    let connection: MainConnection = std::mem::transmute(connection);
                    let set: SetProperty = std::mem::transmute(set);
                    let id = connection();
                    let key = NSString::from_str("SetsCursorInBackground");
                    let on = NSNumber::numberWithBool(true);
                    Some(set(id, id, &*key, &*on))
                }
            };
            if done != Some(0) {
                crate::app_warn!("pointer: its shape cannot change over other apps: {done:?}");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Shape;

    #[test]
    fn a_button_gets_the_hand_and_anything_unknown_the_arrow() {
        assert_eq!(Shape::from_css("pointer"), Shape::Hand);
        assert_eq!(Shape::from_css("grab"), Shape::OpenHand);
        for cursor in ["default", "auto", "url(x.png), auto"] {
            assert_eq!(Shape::from_css(cursor), Shape::Arrow);
        }
    }
}
