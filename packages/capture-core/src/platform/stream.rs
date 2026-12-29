//! A region of the screen as a stream: every frame the display shows, up to 60 per second.
//!
//! ScreenCaptureKit gives them, from macOS 12.3. The app also runs on 12.0, where a linked
//! framework that is missing would keep it from opening, so it is loaded when it is needed
//! and its classes are looked up by name. Without it, the region is grabbed over and over.

use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, NSObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_media::{CMSampleBuffer, CMTime, CMTimeFlags};
use objc2_core_video::{
    kCVPixelFormatType_32BGRA, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetHeight, CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
};
use objc2_foundation::{NSArray, NSError, NSInteger};

use crate::error::{CaptureError, CaptureResult};
use crate::frames::{FrameQueue, Next};
use crate::types::{DisplayInfo, Region};

/// Frames asked for. A mouse wheel or a trackpad moves a page a few points in each.
pub const FRAMES_PER_SECOND: u32 = 60;
/// Surfaces the system may fill while one is being copied.
const SURFACES: NSInteger = 6;
/// How long the system may take to answer, or to send the first frame.
const PATIENCE: Duration = Duration::from_secs(2);
/// `SCStreamErrorUserStopped`: "Stop sharing", in the menu bar.
const USER_STOPPED: NSInteger = -3817;

/// Takes one picture of the region. For when there is no stream.
pub type Grab = Box<dyn Fn() -> CaptureResult<image::RgbaImage> + Send>;

enum Source {
    ScreenCaptureKit {
        stream: Retained<AnyObject>,
        output: Retained<Output>,
    },
    Grabs {
        stop: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    },
}

/// Frames of a region, until it is dropped.
pub struct RegionStream {
    queue: Arc<FrameQueue>,
    source: Source,
}

impl RegionStream {
    /// Every frame the display shows of `region`, without the windows in `left_out`. A
    /// region that does not change sends nothing after the first frame.
    pub fn start(display: &DisplayInfo, region: Region, left_out: &[u32]) -> CaptureResult<Self> {
        let queue = Arc::new(FrameQueue::default());
        let source = start_stream(display, region, left_out, queue.clone())?;
        Ok(Self { queue, source })
    }

    /// The same out of single pictures, as fast as they can be taken.
    pub fn from_grabs(grab: Grab) -> Self {
        let queue = Arc::new(FrameQueue::default());
        let stop = Arc::new(AtomicBool::new(false));
        let (frames, stopped) = (queue.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let interval = Duration::from_secs(1) / FRAMES_PER_SECOND;
            let mut last = None;
            while !stopped.load(Ordering::SeqCst) {
                let started = Instant::now();
                match grab() {
                    // As the stream does, only what changed.
                    Ok(frame) if last.as_ref() == Some(&frame) => {}
                    Ok(frame) => {
                        last = Some(frame.clone());
                        frames.push(frame);
                    }
                    Err(error) => return frames.fail(error),
                }
                std::thread::sleep(interval.saturating_sub(started.elapsed()));
            }
        });
        Self {
            queue,
            source: Source::Grabs {
                stop,
                thread: Some(thread),
            },
        }
    }

    /// Whether the frames come from the system's stream, and not from single pictures.
    pub fn is_live(&self) -> bool {
        matches!(self.source, Source::ScreenCaptureKit { .. })
    }

    pub fn next(&self, wait: Duration) -> CaptureResult<Next> {
        self.queue.next(wait)
    }

    /// Frames received, and how many of them were dropped because nobody took them.
    pub fn counts(&self) -> (u32, u32) {
        self.queue.counts()
    }
}

impl Drop for RegionStream {
    fn drop(&mut self) {
        let ended = self.queue.has_ended();
        self.queue.end();
        match &mut self.source {
            Source::ScreenCaptureKit { stream, output } => {
                if ended {
                    return;
                }
                let (done, stopped) = mpsc::channel();
                // The output has to outlive the stream.
                let kept = output.clone();
                let handler = RcBlock::new(move |_: *mut NSError| {
                    let _ = (&kept, done.send(()));
                });
                // SAFETY: the method takes a block with one, nullable, error.
                let _: () =
                    unsafe { msg_send![&**stream, stopCaptureWithCompletionHandler: &*handler] };
                let _ = stopped.recv_timeout(PATIENCE);
            }
            Source::Grabs { stop, thread } => {
                stop.store(true, Ordering::SeqCst);
                if let Some(thread) = thread.take() {
                    let _ = thread.join();
                }
            }
        }
    }
}

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and `Output` has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "BetterScreenshootStreamOutput"]
    #[ivars = Arc<FrameQueue>]
    struct Output;

    impl Output {
        // SAFETY: both signatures are the ones of SCStreamOutput and SCStreamDelegate.
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn received(&self, _stream: &AnyObject, sample: &CMSampleBuffer, _kind: NSInteger) {
            if let Some(frame) = rgba_from_sample(sample) {
                self.ivars().push(frame);
            }
        }

        #[unsafe(method(stream:didStopWithError:))]
        fn stopped(&self, _stream: &AnyObject, error: &NSError) {
            if error.code() == USER_STOPPED {
                self.ivars().end();
            } else {
                self.ivars().fail(failure("the stream stopped", error));
            }
        }
    }
);

impl Output {
    fn new(queue: Arc<FrameQueue>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(queue);
        // SAFETY: the plain initializer of NSObject.
        unsafe { msg_send![super(this), init] }
    }
}

fn failure(what: &str, error: &NSError) -> CaptureError {
    CaptureError::CaptureFailed(format!("{what}: {} {}", error.domain(), error.code()))
}

fn missing(what: &str) -> CaptureError {
    CaptureError::CaptureFailed(format!("ScreenCaptureKit has no {what}"))
}

/// A class of ScreenCaptureKit, loading it the first time.
fn class(name: &std::ffi::CStr) -> CaptureResult<&'static AnyClass> {
    extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    }
    const RTLD_LAZY: c_int = 1;
    const PATH: &std::ffi::CStr =
        c"/System/Library/Frameworks/ScreenCaptureKit.framework/ScreenCaptureKit";
    static LOADED: std::sync::Once = std::sync::Once::new();
    // SAFETY: a system framework, never unloaded. When it is missing, no class is found.
    LOADED.call_once(|| unsafe {
        dlopen(PATH.as_ptr(), RTLD_LAZY);
    });
    AnyClass::get(name).ok_or_else(|| missing(&name.to_string_lossy()))
}

/// What the system can record now, which it tells on another thread.
fn shareable_content() -> CaptureResult<Retained<AnyObject>> {
    struct Answer(CaptureResult<Retained<AnyObject>>);
    // SAFETY: SCShareableContent is an immutable list that Apple hands across threads.
    unsafe impl Send for Answer {}

    let (send, receive) = mpsc::channel();
    let handler = RcBlock::new(move |content: *mut AnyObject, error: *mut NSError| {
        // SAFETY: the system passes a valid object or null in each.
        let answer = match (unsafe { Retained::retain(content) }, unsafe {
            error.as_ref()
        }) {
            (Some(content), _) => Ok(content),
            (None, Some(error)) => Err(failure("no list of displays", error)),
            (None, None) => Err(missing("list of displays")),
        };
        let _ = send.send(Answer(answer));
    });
    // Windows that are about to be shown are left out too, so not only those on screen.
    // SAFETY: the signature is the documented one.
    let _: () = unsafe {
        msg_send![
            class(c"SCShareableContent")?,
            getShareableContentExcludingDesktopWindows: false,
            onScreenWindowsOnly: false,
            completionHandler: &*handler
        ]
    };
    receive
        .recv_timeout(PATIENCE)
        .map_err(|_| missing("answer"))?
        .0
}

fn start_stream(
    display: &DisplayInfo,
    region: Region,
    left_out: &[u32],
    queue: Arc<FrameQueue>,
) -> CaptureResult<Source> {
    // The same rows and columns `capture_region_rgba` gives.
    let x = region.x.max(0) as f64;
    let y = region.y.max(0) as f64;
    let width = (region.width as f64).min(display.width as f64 - x);
    let height = (region.height as f64).min(display.height as f64 - y);
    if width < 1.0 || height < 1.0 {
        return Err(CaptureError::InvalidRegion {
            message: "the region is outside the display".into(),
        });
    }

    let content = shareable_content()?;
    // SAFETY: every message below goes to the class that documents it, with its types.
    unsafe {
        let displays: Retained<NSArray<AnyObject>> = msg_send![&*content, displays];
        let shown = displays
            .iter()
            .find(|shown| {
                let id: u32 = msg_send![&**shown, displayID];
                id == display.id
            })
            .ok_or(CaptureError::DisplayNotFound(display.id))?;
        let windows: Retained<NSArray<AnyObject>> = msg_send![&*content, windows];
        let hidden: Vec<Retained<AnyObject>> = windows
            .iter()
            .filter(|window| {
                let id: u32 = msg_send![&**window, windowID];
                left_out.contains(&id)
            })
            .collect();
        if hidden.len() < left_out.len() {
            return Err(missing("window to leave out"));
        }
        let hidden = NSArray::from_retained_slice(&hidden);

        let filter: Allocated<AnyObject> = msg_send![class(c"SCContentFilter")?, alloc];
        let filter: Retained<AnyObject> =
            msg_send![filter, initWithDisplay: &*shown, excludingWindows: &*hidden];

        let settings: Retained<AnyObject> = msg_send![class(c"SCStreamConfiguration")?, new];
        let area = CGRect::new(CGPoint::new(x, y), CGSize::new(width, height));
        let pixels = |points: f64| (points * display.scale_factor).round() as usize;
        let interval = CMTime {
            value: 1,
            timescale: FRAMES_PER_SECOND as i32,
            flags: CMTimeFlags::Valid,
            epoch: 0,
        };
        let _: () = msg_send![&*settings, setSourceRect: area];
        let _: () = msg_send![&*settings, setWidth: pixels(width)];
        let _: () = msg_send![&*settings, setHeight: pixels(height)];
        let _: () = msg_send![&*settings, setMinimumFrameInterval: interval];
        let _: () = msg_send![&*settings, setPixelFormat: kCVPixelFormatType_32BGRA];
        let _: () = msg_send![&*settings, setShowsCursor: false];
        let _: () = msg_send![&*settings, setQueueDepth: SURFACES];

        let output = Output::new(queue);
        let stream: Allocated<AnyObject> = msg_send![class(c"SCStream")?, alloc];
        let stream: Retained<AnyObject> = msg_send![
            stream,
            initWithFilter: &*filter,
            configuration: &*settings,
            delegate: &*output
        ];
        let frames: DispatchRetained<DispatchQueue> =
            DispatchQueue::new("com.betterscreenshoot.stream", None);
        let added: Result<(), Retained<NSError>> = msg_send![
            &*stream,
            addStreamOutput: &*output,
            type: 0 as NSInteger,
            sampleHandlerQueue: &*frames,
            error: _
        ];
        added.map_err(|error| failure("no output", &error))?;

        let (send, started) = mpsc::channel();
        let handler = RcBlock::new(move |error: *mut NSError| {
            let _ = send.send(match error.as_ref() {
                Some(error) => Err(failure("the stream did not start", error)),
                None => Ok(()),
            });
        });
        let _: () = msg_send![&*stream, startCaptureWithCompletionHandler: &*handler];
        started
            .recv_timeout(PATIENCE)
            .map_err(|_| missing("stream"))??;
        Ok(Source::ScreenCaptureKit { stream, output })
    }
}

/// Copies a frame. `None` when it has no picture, which is how "nothing changed" comes.
fn rgba_from_sample(sample: &CMSampleBuffer) -> Option<image::RgbaImage> {
    // SAFETY: the sample is valid during the callback, and so are its bytes while locked.
    unsafe {
        let buffer = sample.image_buffer()?;
        if CVPixelBufferGetPixelFormatType(&buffer) != kCVPixelFormatType_32BGRA
            || CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::ReadOnly) != 0
        {
            return None;
        }
        let (width, height) = (
            CVPixelBufferGetWidth(&buffer),
            CVPixelBufferGetHeight(&buffer),
        );
        let stride = CVPixelBufferGetBytesPerRow(&buffer);
        let base = CVPixelBufferGetBaseAddress(&buffer).cast::<u8>();
        let frame = (!base.is_null() && stride >= width * 4).then(|| {
            let mut pixels = vec![0u8; width * height * 4];
            for (row, target) in pixels.chunks_exact_mut((width * 4).max(1)).enumerate() {
                let source = std::slice::from_raw_parts(base.add(row * stride), width * 4);
                for (rgba, bgra) in target.chunks_exact_mut(4).zip(source.chunks_exact(4)) {
                    rgba.copy_from_slice(&[bgra[2], bgra[1], bgra[0], 255]);
                }
            }
            pixels
        });
        CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::ReadOnly);
        image::RgbaImage::from_raw(width as u32, height as u32, frame?)
    }
}
