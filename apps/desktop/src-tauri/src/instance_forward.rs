//! macOS launches a second process for `betterscreenshoot://` and drops the
//! URL on the floor: the single-instance plugin forwards argv only, and Launch
//! Services puts the URL in an Apple event, not in argv.
//!
//! If another instance already holds the socket, read that event and send the
//! URL across before exiting. The running app already dispatches
//! `betterscreenshoot://` arguments.

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const SOCKET_PATH: &str = "/tmp/com_betterscreenshoot_app_si.sock";

static STREAM: Mutex<Option<UnixStream>> = Mutex::new(None);
static SENT: AtomicBool = AtomicBool::new(false);

pub fn forward_to_primary_instance() {
    #[cfg(target_os = "macos")]
    macos::forward();
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{finish, SOCKET_PATH, STREAM};

    use std::ffi::{c_void, CStr, CString};
    use std::os::raw::c_char;
    use std::os::unix::net::UnixStream;
    use std::thread;
    use std::time::Duration;

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn objc_allocateClassPair(
            superclass: *mut c_void,
            name: *const c_char,
            extra_bytes: usize,
        ) -> *mut c_void;
        fn objc_registerClassPair(cls: *mut c_void);
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn class_addMethod(
            cls: *mut c_void,
            name: *mut c_void,
            imp: *const c_void,
            types: *const c_char,
        ) -> u8;
        fn objc_msgSend();
    }

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {
        fn NSApplicationLoad() -> u8;
    }

    #[repr(C)]
    struct AEDesc {
        descriptor_type: u32,
        data_handle: *mut c_void,
    }

    #[link(name = "CoreServices", kind = "framework")]
    extern "C" {
        fn AEInstallEventHandler(
            event_class: u32,
            event_id: u32,
            handler: unsafe extern "C" fn(*const AEDesc, *mut AEDesc, isize) -> i32,
            refcon: isize,
            is_sys_handler: u8,
        ) -> i32;
        fn AEGetParamPtr(
            event: *const AEDesc,
            keyword: u32,
            desired_type: u32,
            actual_type: *mut u32,
            data: *mut c_void,
            maximum_size: isize,
            actual_size: *mut isize,
        ) -> i32;
    }

    pub fn forward() {
        let stream = match UnixStream::connect(SOCKET_PATH) {
            Ok(stream) => stream,
            Err(_) => return,
        };
        if let Ok(mut slot) = STREAM.lock() {
            *slot = Some(stream);
        }

        thread::spawn(|| {
            thread::sleep(Duration::from_millis(1000));
            finish(Vec::new());
        });

        unsafe {
            install_apple_event_handler();
            let _ = NSApplicationLoad();
            install_delegate_and_run();
        }
        finish(Vec::new());
    }

    unsafe fn install_apple_event_handler() {
        // kInternetEventClass / kAEGetURL == 'GURL'
        let _ = AEInstallEventHandler(0x4755_524C, 0x4755_524C, handle_get_url, 0, 0);
    }

    unsafe extern "C" fn handle_get_url(event: *const AEDesc, _: *mut AEDesc, _: isize) -> i32 {
        let mut buffer = [0u8; 2048];
        let mut actual_type = 0u32;
        let mut actual_size = 0isize;
        // typeUTF8Text == 'utf8', keyDirectObject == '----'
        let status = AEGetParamPtr(
            event,
            0x2D2D_2D2D,
            0x7574_6638,
            &mut actual_type,
            buffer.as_mut_ptr() as *mut c_void,
            buffer.len() as isize,
            &mut actual_size,
        );
        if status == 0 && actual_size > 0 {
            let length = (actual_size as usize).min(buffer.len());
            if let Ok(url) = std::str::from_utf8(&buffer[..length]) {
                finish(vec![url.to_string()]);
            }
        }
        0
    }

    unsafe fn install_delegate_and_run() {
        let nsobject = class("NSObject");
        let name = CString::new("BSDeepLinkForwarder").unwrap();
        let cls = objc_allocateClassPair(nsobject, name.as_ptr(), 0);
        if cls.is_null() {
            return;
        }
        let types = CString::new("v@:@@").unwrap();
        let added = class_addMethod(
            cls,
            selector("application:openURLs:"),
            open_urls as *const c_void,
            types.as_ptr(),
        );
        if added == 0 {
            return;
        }
        objc_registerClassPair(cls);

        let delegate = msg0(cls, selector("new"));
        let app = msg0(class("NSApplication"), selector("sharedApplication"));
        if app.is_null() {
            return;
        }
        let set_delegate: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) =
            std::mem::transmute(objc_msgSend as *const ());
        set_delegate(app, selector("setDelegate:"), delegate);
        let set_policy: unsafe extern "C" fn(*mut c_void, *mut c_void, isize) =
            std::mem::transmute(objc_msgSend as *const ());
        // NSApplicationActivationPolicyAccessory
        set_policy(app, selector("setActivationPolicy:"), 1);
        let run: unsafe extern "C" fn(*mut c_void, *mut c_void) =
            std::mem::transmute(objc_msgSend as *const ());
        run(app, selector("run"));
    }

    unsafe extern "C" fn open_urls(
        _: *mut c_void,
        _: *mut c_void,
        _: *mut c_void,
        urls: *mut c_void,
    ) {
        finish(read_urls(urls));
    }

    unsafe fn read_urls(urls: *mut c_void) -> Vec<String> {
        if urls.is_null() {
            return Vec::new();
        }
        let count_fn: unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize =
            std::mem::transmute(objc_msgSend as *const ());
        let at: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let n = count_fn(urls, selector("count"));
        let mut out = Vec::with_capacity(n);
        for index in 0..n {
            let url = at(urls, selector("objectAtIndex:"), index);
            if url.is_null() {
                continue;
            }
            let text = msg0(url, selector("absoluteString"));
            if text.is_null() {
                continue;
            }
            let utf8: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_char =
                std::mem::transmute(objc_msgSend as *const ());
            let bytes = utf8(text, selector("UTF8String"));
            if bytes.is_null() {
                continue;
            }
            if let Ok(value) = CStr::from_ptr(bytes).to_str() {
                out.push(value.to_string());
            }
        }
        out
    }

    fn class(name: &str) -> *mut c_void {
        let c = CString::new(name).unwrap();
        unsafe { objc_getClass(c.as_ptr()) }
    }

    fn selector(name: &str) -> *mut c_void {
        let c = CString::new(name).unwrap();
        unsafe { sel_registerName(c.as_ptr()) }
    }

    unsafe fn msg0(receiver: *mut c_void, sel: *mut c_void) -> *mut c_void {
        if receiver.is_null() {
            return std::ptr::null_mut();
        }
        let send: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        send(receiver, sel)
    }
}

fn finish(urls: Vec<String>) {
    if SENT.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Some(mut stream) = STREAM.lock().ok().and_then(|mut guard| guard.take()) {
        let _ = write_payload(&mut stream, &urls);
        let _ = stream.flush();
    }
    std::process::exit(0);
}

fn write_payload(stream: &mut UnixStream, urls: &[String]) -> std::io::Result<()> {
    let cwd = std::env::current_dir()
        .ok()
        .and_then(|path| path.into_os_string().into_string().ok())
        .unwrap_or_default();
    let mut args: Vec<String> = std::env::args().collect();
    for url in urls {
        if url.starts_with("betterscreenshoot://") && !args.iter().any(|arg| arg == url) {
            args.push(url.clone());
        }
    }
    let mut buf = Vec::new();
    buf.extend_from_slice(cwd.as_bytes());
    buf.extend_from_slice(b"\0\0");
    for (index, arg) in args.iter().enumerate() {
        if index > 0 {
            buf.push(0);
        }
        buf.extend_from_slice(arg.as_bytes());
    }
    stream.write_all(&buf)
}

#[cfg(test)]
mod tests {
    use super::write_payload;
    use std::io::Read;
    use std::os::unix::net::UnixStream;

    #[test]
    fn payload_appends_the_url_after_argv() {
        let (mut reader, mut writer) = UnixStream::pair().unwrap();
        write_payload(
            &mut writer,
            &["betterscreenshoot://open-history".to_string()],
        )
        .unwrap();
        drop(writer);
        let mut buf = String::new();
        reader.read_to_string(&mut buf).unwrap();
        let (_cwd, args) = buf.split_once("\0\0").unwrap();
        let args: Vec<&str> = args.split('\0').collect();
        assert!(args
            .iter()
            .any(|arg| *arg == "betterscreenshoot://open-history"));
    }
}
