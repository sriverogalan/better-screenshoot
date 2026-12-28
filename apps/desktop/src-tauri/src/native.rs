//! Small AppKit helpers for what Tauri does not expose: overlay window levels, the
//! pasteboard, handing focus back to the previous app, and the current mouse pointer.

#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "macos")]
mod macos {
    use image::RgbaImage;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, ProtocolObject};
    use objc2::{
        define_class, ffi, msg_send, AnyThread, ClassType, DefinedClass, MainThreadMarker,
    };
    use objc2_app_kit::{
        NSApplicationActivationOptions, NSBitmapImageFileType, NSBitmapImageRep, NSCursor, NSEvent,
        NSPanel, NSPasteboard, NSPasteboardTypePNG, NSPasteboardWriting, NSRunningApplication,
        NSTrackingArea, NSTrackingAreaOptions, NSWindow, NSWindowAnimationBehavior,
        NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
    };
    use objc2_foundation::{
        NSArray, NSData, NSDictionary, NSObject, NSPoint, NSRect, NSSize, NSString, NSURL,
    };
    use tauri::{AppHandle, Emitter, WebviewWindow};

    /// Above the menu bar, the Dock and full-screen apps, like the system's own selector.
    const OVERLAY_LEVEL: isize = 1_000;

    /// On every Space of its display, full-screen apps included, and still while the user
    /// moves between them.
    pub(super) fn every_space() -> NSWindowCollectionBehavior {
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle
    }

    /// Keeps a window in place when the user changes to another Space. It stays at its own
    /// level, below the region selector.
    pub fn show_on_every_space(window: &WebviewWindow) {
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(pointer) = target.ns_window() {
                // SAFETY: Tauri hands out its own live NSWindow, and this runs on the main thread.
                let ns_window = unsafe { &*(pointer as *const NSWindow) };
                ns_window.setCollectionBehavior(every_space());
            }
        });
    }

    /// While `on`, showing the window brings it to the Space the user is on. A window goes
    /// back to its earlier Space otherwise, even after being hidden, and takes the user there.
    ///
    /// It is on every Space for that moment, and then stays on the current one. The behavior
    /// macOS has for this, `MoveToActiveSpace`, left the window on its earlier Space.
    pub fn set_moves_to_active_space(window: &WebviewWindow, on: bool) {
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(pointer) = target.ns_window() {
                // SAFETY: as above.
                let ns_window = unsafe { &*(pointer as *const NSWindow) };
                let mut behavior = ns_window.collectionBehavior();
                behavior.set(NSWindowCollectionBehavior::CanJoinAllSpaces, on);
                ns_window.setCollectionBehavior(behavior);
            }
        });
    }

    /// Puts a window above everything, on whichever Space the user is looking at.
    pub fn raise_above_everything(window: &WebviewWindow) {
        show_on_every_space(window);
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(pointer) = target.ns_window() {
                // SAFETY: as above.
                let ns_window = unsafe { &*(pointer as *const NSWindow) };
                ns_window.setLevel(OVERLAY_LEVEL);
            }
        });
    }

    /// Lets a window appear over another app's full screen, and be clicked without making this
    /// the active app. macOS keeps the ordinary windows of an app with a Dock icon out of
    /// there, whatever their level. Call it before the window is shown.
    ///
    /// What counts is a style that only panels accept, and Tauri only makes ordinary windows.
    /// So the window is a panel just while the style is set. It cannot stay one: the webview
    /// observes it through its class, and closing it then crashes the app.
    pub fn make_non_activating(window: &WebviewWindow) {
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            let Ok(pointer) = target.ns_window() else {
                return;
            };
            // SAFETY: Tauri hands out its own live NSWindow, and this runs on the main thread.
            let ns_window = unsafe { &*(pointer as *const NSWindow) };
            let style = ns_window.styleMask() | NSWindowStyleMask::NonactivatingPanel;
            let object = pointer.cast::<AnyObject>();
            // SAFETY: NSPanel is an NSWindow and is not larger than the window's own class,
            // which adds a field to NSWindow. The class goes back before anything else runs.
            unsafe {
                let class = ffi::object_setClass(object, NSPanel::class());
                ns_window.setStyleMask(style);
                ffi::object_setClass(object, class);
            }
        });
    }

    /// Makes a window appear and leave at once. Windows fade out when hidden, and the
    /// fading window ended up in the capture.
    pub fn disable_window_animation(window: &WebviewWindow) {
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(pointer) = target.ns_window() {
                // SAFETY: as above.
                let ns_window = unsafe { &*(pointer as *const NSWindow) };
                ns_window.setAnimationBehavior(NSWindowAnimationBehavior::None);
            }
        });
    }

    struct PointerWatcherIvars {
        app: AppHandle,
        label: String,
        event: &'static str,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and this has no `Drop`.
        #[unsafe(super(NSObject))]
        #[ivars = PointerWatcherIvars]
        struct PointerWatcher;

        impl PointerWatcher {
            #[unsafe(method(mouseEntered:))]
            fn mouse_entered(&self, _event: &NSEvent) {
                self.tell(true);
            }

            #[unsafe(method(mouseExited:))]
            fn mouse_exited(&self, _event: &NSEvent) {
                self.tell(false);
            }
        }
    );

    impl PointerWatcher {
        fn tell(&self, over: bool) {
            let ivars = self.ivars();
            let _ = ivars.app.emit_to(ivars.label.as_str(), ivars.event, over);
        }
    }

    /// Sends `event` to the window's page, with true or false, when the pointer enters or
    /// leaves the window. The webview only follows the pointer in the window that has the
    /// keyboard, so `:hover` does nothing while the user is in another app.
    pub fn watch_pointer(window: &WebviewWindow, event: &'static str) {
        static WATCHER: u8 = 0;

        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            let Ok(pointer) = target.ns_window() else {
                return;
            };
            // SAFETY: as above.
            let ns_window = unsafe { &*(pointer as *const NSWindow) };
            let Some(view) = ns_window.contentView() else {
                return;
            };
            let watcher = PointerWatcher::alloc().set_ivars(PointerWatcherIvars {
                app: tauri::Manager::app_handle(&target).clone(),
                label: target.label().to_owned(),
                event,
            });
            // SAFETY: `init` of NSObject. The area does not retain its owner, so the view
            // that has the area keeps the watcher alive for as long as it lives.
            unsafe {
                let watcher: Retained<PointerWatcher> = msg_send![super(watcher), init];
                let area = NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    view.bounds(),
                    NSTrackingAreaOptions::MouseEnteredAndExited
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
        });
    }

    /// Gives a window another size, in points, in a single step. The point `hold` stays where
    /// it is on the screen: a share of the width and the height from the top left corner.
    /// With `keep_on_screen`, the window moves as much as it needs to be seen whole.
    pub fn resize_around(
        window: &WebviewWindow,
        size: (f64, f64),
        hold: (f64, f64),
        keep_on_screen: bool,
    ) {
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(pointer) = target.ns_window() {
                // SAFETY: as above.
                let ns_window = unsafe { &*(pointer as *const NSWindow) };
                let mut frame = frame_around(ns_window.frame(), size, hold);
                if let Some(screen) = ns_window.screen().filter(|_| keep_on_screen) {
                    frame = frame_inside(frame, screen.visibleFrame());
                }
                ns_window.setFrame_display(frame, true);
                // The shadow follows the shape of the picture.
                ns_window.invalidateShadow();
            }
        });
    }

    /// AppKit counts from the bottom of the screen, and `hold` from the top of the window.
    fn frame_around(frame: NSRect, (width, height): (f64, f64), hold: (f64, f64)) -> NSRect {
        let (left, top) = (hold.0.clamp(0.0, 1.0), hold.1.clamp(0.0, 1.0));
        NSRect::new(
            NSPoint::new(
                frame.origin.x + left * (frame.size.width - width),
                frame.origin.y + (1.0 - top) * (frame.size.height - height),
            ),
            NSSize::new(width, height),
        )
    }

    /// Moves `frame` into `area`. The top right corner, where the buttons are, goes first when
    /// it is too large.
    fn frame_inside(frame: NSRect, area: NSRect) -> NSRect {
        let x = frame
            .origin
            .x
            .max(area.origin.x)
            .min(area.origin.x + area.size.width - frame.size.width);
        let y = frame
            .origin
            .y
            .max(area.origin.y)
            .min(area.origin.y + area.size.height - frame.size.height);
        NSRect::new(NSPoint::new(x, y), frame.size)
    }

    /// Shows a window on top without taking the keyboard from the app the user is in.
    /// Must run on the main thread.
    pub fn show_without_focus(window: &WebviewWindow) {
        if let Ok(pointer) = window.ns_window() {
            // SAFETY: as above.
            let ns_window = unsafe { &*(pointer as *const NSWindow) };
            ns_window.orderFrontRegardless();
        }
    }

    /// Shows a window again behind everything else, for one the user was not using.
    pub fn show_behind(window: &WebviewWindow) {
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(pointer) = target.ns_window() {
                // SAFETY: as above.
                let ns_window = unsafe { &*(pointer as *const NSWindow) };
                ns_window.orderBack(None);
            }
        });
    }

    /// The number the window server knows a window by. Must run on the main thread.
    pub fn window_number(window: &WebviewWindow) -> Option<u32> {
        MainThreadMarker::new()?;
        let pointer = window.ns_window().ok()?;
        // SAFETY: as above.
        let ns_window = unsafe { &*(pointer as *const NSWindow) };
        u32::try_from(ns_window.windowNumber())
            .ok()
            .filter(|number| *number != 0)
    }

    /// Whether the user can see the window now. Tauri also calls a window visible when it is
    /// on a Space the user is not looking at.
    pub fn is_on_screen(window: &WebviewWindow) -> bool {
        if !window.is_visible().unwrap_or(false) {
            return false;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let target = window.clone();
        // Runs at once when this is already the main thread.
        let asked = window.run_on_main_thread(move || {
            let _ = sender.send(window_number(&target));
        });
        asked.is_ok()
            && receiver
                .recv()
                .ok()
                .flatten()
                .is_some_and(capture_core::window_is_on_screen)
    }

    /// Gives the keyboard back to the app the user was in before ours took it.
    pub fn activate_previous_app(app: &AppHandle) {
        let Some(pid) = capture_core::frontmost_app_pid() else {
            return;
        };
        let _ = app.run_on_main_thread(move || {
            if let Some(previous) =
                NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)
            {
                previous.activateWithOptions(NSApplicationActivationOptions::empty());
            }
        });
    }

    /// Whether this is the app in front, the one with the menu bar. `NSApplication` cannot
    /// say: it also calls itself active while a panel of an app in the background has the
    /// keyboard.
    pub fn is_active_app() -> bool {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .is_some_and(|front| front.processIdentifier() as u32 == std::process::id())
    }

    pub fn mouse_button_is_down() -> bool {
        NSEvent::pressedMouseButtons() != 0
    }

    /// Copies PNG bytes as they are, which is also what the system's screenshots put there.
    pub fn copy_png(bytes: &[u8]) -> bool {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        let data = NSData::with_bytes(bytes);
        pasteboard.setData_forType(Some(&data), unsafe { NSPasteboardTypePNG })
    }

    /// Copies the file itself, so a GIF pastes into Finder, Slack or Mail still animated.
    pub fn copy_file(path: &str) -> bool {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        let writable: Retained<ProtocolObject<dyn NSPasteboardWriting>> =
            ProtocolObject::from_retained(url);
        pasteboard.writeObjects(&NSArray::from_retained_slice(&[writable]))
    }

    /// The mouse pointer as drawn on screen, with its hot spot in points.
    pub struct PointerSprite {
        pub image: RgbaImage,
        /// Size in points. `image` may have more pixels than this.
        pub width: f64,
        pub hot_x: f64,
        pub hot_y: f64,
    }

    /// Must run on the main thread.
    pub fn pointer_sprite() -> Option<PointerSprite> {
        MainThreadMarker::new()?;
        #[allow(deprecated)]
        let cursor = NSCursor::currentSystemCursor().unwrap_or_else(NSCursor::arrowCursor);
        let picture = cursor.image();
        let hot_spot = cursor.hotSpot();
        let size = picture.size();
        let tiff = picture.TIFFRepresentation()?;
        // The TIFF holds one picture per scale; the last is the most detailed.
        let reps = NSBitmapImageRep::imageRepsWithData(&tiff);
        let best = reps
            .iter()
            .filter_map(|rep| rep.downcast::<NSBitmapImageRep>().ok())
            .max_by_key(|rep| rep.pixelsWide())
            .or_else(|| NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &tiff))?;
        let png = unsafe {
            best.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }?;
        let image = image::load_from_memory(&png.to_vec()).ok()?.to_rgba8();
        Some(PointerSprite {
            image,
            width: size.width,
            hot_x: hot_spot.x,
            hot_y: hot_spot.y,
        })
    }
    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn floating_windows_stay_on_every_space_and_over_full_screen_apps() {
            let behavior = every_space();
            assert!(behavior.contains(NSWindowCollectionBehavior::CanJoinAllSpaces));
            assert!(behavior.contains(NSWindowCollectionBehavior::Stationary));
            assert!(behavior.contains(NSWindowCollectionBehavior::FullScreenAuxiliary));
        }

        #[test]
        fn a_resized_window_keeps_the_point_it_is_held_by() {
            let frame = NSRect::new(NSPoint::new(100.0, 200.0), NSSize::new(400.0, 300.0));
            let origin = |hold| {
                let resized = frame_around(frame, (800.0, 600.0), hold);
                assert_eq!((resized.size.width, resized.size.height), (800.0, 600.0));
                (resized.origin.x, resized.origin.y)
            };
            // Top left: x = 100, top = 500.
            assert_eq!(origin((0.0, 0.0)), (100.0, -100.0));
            // Top right: right = 500, top = 500.
            assert_eq!(origin((1.0, 0.0)), (-300.0, -100.0));
            // Bottom left.
            assert_eq!(origin((0.0, 1.0)), (100.0, 200.0));
            assert_eq!(origin((0.5, 0.5)), (-100.0, 50.0));
        }

        #[test]
        fn a_window_that_must_be_seen_whole_moves_into_the_screen() {
            let area = NSRect::new(NSPoint::new(0.0, 50.0), NSSize::new(1000.0, 800.0));
            let origin = |x, y, width, height| {
                let frame = NSRect::new(NSPoint::new(x, y), NSSize::new(width, height));
                let moved = frame_inside(frame, area).origin;
                (moved.x, moved.y)
            };
            assert_eq!(origin(100.0, 100.0, 400.0, 300.0), (100.0, 100.0));
            assert_eq!(origin(-250.0, 0.0, 400.0, 300.0), (0.0, 50.0));
            assert_eq!(origin(900.0, 700.0, 400.0, 300.0), (600.0, 550.0));
            // Wider than the screen: its right side is the one that is seen.
            assert_eq!(origin(0.0, 100.0, 1200.0, 300.0), (-200.0, 100.0));
        }
    }
}
