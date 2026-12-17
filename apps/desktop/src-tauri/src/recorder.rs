//! Recording a region over time: an animated GIF, or one tall image of a scrolling page.
//!
//! Both work the same way for the user. The region stays outlined on screen and a small
//! bar next to it says what is happening and has the buttons to finish or cancel. Nothing
//! stops on its own guess; the only automatic end is a generous limit.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use capture_core::types::{DisplayInfo, Region};
use capture_core::{gif_dimensions, GifRecorder, PushOutcome, ScrollStitcher};
use image::RgbaImage;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::commands::capture::{finalize_capture, library_file_path, SavedCapture};
use crate::display_geometry::{self, DesktopRect};
use crate::errors::{app_error, parse_invoke_error};
use crate::state::AppState;
use crate::{capture_prep, capture_session, editor, native};

const BAR_LABEL: &str = "recorder";
const FRAME_LABEL: &str = "recorder-frame";
const BAR_SIZE: (f64, f64) = (400.0, 60.0);
/// Outline around the region. It is drawn outside of it, so it is never recorded.
const FRAME_MARGIN: f64 = 4.0;

const GIF_FRAME_INTERVAL: Duration = Duration::from_millis(80);
const GIF_MAX_DURATION: Duration = Duration::from_secs(60);
const SCROLL_FRAME_INTERVAL: Duration = Duration::from_millis(90);
const SCROLL_MAX_DURATION: Duration = Duration::from_secs(300);
/// Frames without overlap before telling the user they scrolled too fast.
const LOST_AFTER: u32 = 3;
/// How often the Screen Recording permission is checked again while recording.
const PERMISSION_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Gif,
    Scroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// The region is chosen; the GIF starts when the user says so.
    Ready,
    Recording,
    /// Writing the result.
    Finishing,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub kind: Kind,
    pub phase: Phase,
    pub elapsed_ms: u64,
    pub max_ms: u64,
    /// Scroll only: height of the image so far, in pixels.
    pub height: u32,
    /// Scroll only: the page moved further than one region at once.
    pub lost: bool,
}

#[derive(Default)]
struct Control {
    start: AtomicBool,
    finish: AtomicBool,
    cancel: AtomicBool,
}

struct Active {
    control: Arc<Control>,
    progress: Progress,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

fn active() -> std::sync::MutexGuard<'static, Option<Active>> {
    ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn is_running() -> bool {
    active().is_some()
}

fn report(app: &AppHandle, update: impl FnOnce(&mut Progress)) {
    let progress = {
        let mut active = active();
        let Some(active) = active.as_mut() else {
            return;
        };
        update(&mut active.progress);
        active.progress.clone()
    };
    let _ = app.emit_to(BAR_LABEL, "recorder-progress", progress);
}

#[tauri::command]
pub fn recorder_state() -> Option<Progress> {
    active().as_ref().map(|active| active.progress.clone())
}

/// The main button: starts a GIF that is waiting, finishes anything already recording.
#[tauri::command]
pub fn recorder_advance() {
    if let Some(active) = active().as_ref() {
        match active.progress.phase {
            Phase::Ready => active.control.start.store(true, Ordering::SeqCst),
            Phase::Recording => active.control.finish.store(true, Ordering::SeqCst),
            Phase::Finishing => {}
        }
    }
}

#[tauri::command]
pub fn recorder_cancel() {
    if let Some(active) = active().as_ref() {
        active.control.cancel.store(true, Ordering::SeqCst);
    }
}

/// Runs a recording from the chosen region to the editor.
pub async fn record(app: AppHandle, kind: Kind, display_id: u32, region: Region) {
    let session = capture_session::CaptureSessionGuard::begin(&app);
    if !session.is_owner() || is_running() {
        crate::app_warn!("{kind:?} not started: another capture is running");
        return;
    }

    let control = Arc::new(Control::default());
    *active() = Some(Active {
        control: control.clone(),
        progress: Progress {
            kind,
            phase: if kind == Kind::Gif {
                Phase::Ready
            } else {
                Phase::Recording
            },
            elapsed_ms: 0,
            max_ms: match kind {
                Kind::Gif => GIF_MAX_DURATION,
                Kind::Scroll => SCROLL_MAX_DURATION,
            }
            .as_millis() as u64,
            height: 0,
            lost: false,
        },
    });

    crate::app_trace!("{kind:?} of {}x{} points", region.width, region.height);
    let outcome = run(&app, kind, display_id, region, &control).await;
    *active() = None;
    close_windows(&app);

    match outcome {
        Ok(Some(())) => crate::app_trace!("{kind:?} finished"),
        Ok(None) => {
            crate::app_trace!("{kind:?} cancelled");
            if capture_prep::has_hidden_windows() {
                capture_prep::restore_hidden_windows(&app);
            }
        }
        Err(error) => {
            crate::app_warn!("{kind:?} failed: {error}");
            capture_prep::restore_hidden_windows(&app);
            crate::shortcuts::report_capture_error(&app, &parse_invoke_error(&error));
        }
    }
}

/// `Ok(None)` means the user cancelled.
async fn run(
    app: &AppHandle,
    kind: Kind,
    display_id: u32,
    region: Region,
    control: &Arc<Control>,
) -> Result<Option<()>, String> {
    if !region.validate() {
        return Err(app_error("invalidRegion"));
    }
    let display = app
        .state::<AppState>()
        .provider
        .list_displays()
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|display| display.id == display_id)
        .ok_or_else(|| app_error("noDisplaysFound"))?;

    crate::region_selector::wait_until_gone(app).await?;
    let checker = app.clone();
    let allowed = tauri::async_runtime::spawn_blocking(move || {
        crate::commands::permissions::capture_allowed(&checker)
    })
    .await
    .map_err(|error| error.to_string())?;
    crate::app_trace!("screen recording permission: {allowed}");
    if !allowed {
        return Err(permission_error());
    }

    open_windows(app, &display, region)?;
    native::activate_previous_app(app);

    let worker = app.clone();
    let control = control.clone();
    match kind {
        Kind::Gif => {
            let recorded = tauri::async_runtime::spawn_blocking(move || {
                record_gif(&worker, &control, display, region)
            })
            .await
            .map_err(|error| error.to_string())??;
            let Some(record) = recorded else {
                return Ok(None);
            };
            crate::commands::history::insert_record(
                app,
                &record.id,
                &record.file_path,
                record.width,
                record.height,
                &record.created_at,
            )
            .await?;
            let _ = app.emit("history-changed", ());
            if crate::shortcuts::setting(app, |settings| settings.auto_copy) {
                crate::clipboard::copy_file(app, Path::new(&record.file_path))?;
            }
            close_windows(app);
            editor::present(app, &record)?;
        }
        Kind::Scroll => {
            let stitched = tauri::async_runtime::spawn_blocking(move || {
                let mut screen = LiveScreen::new(&worker, display, region, false);
                record_scroll(&mut screen, &control)
            })
            .await
            .map_err(|error| error.to_string())??;
            let Some(image) = stitched else {
                return Ok(None);
            };
            let encoded = tauri::async_runtime::spawn_blocking(move || {
                capture_core::encode::encode_png(image)
            })
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
            close_windows(app);
            finalize_capture(app, encoded).await?;
        }
    }
    Ok(Some(()))
}

/// What a recording needs from the outside, so the recording itself can be tested.
trait Screen {
    fn grab(&mut self) -> Result<RgbaImage, String>;
    fn allowed(&mut self) -> bool;
    fn report(&mut self, update: &mut dyn FnMut(&mut Progress));
}

struct LiveScreen {
    app: AppHandle,
    display: DisplayInfo,
    region: Region,
    /// Window-server images leave the mouse pointer out.
    with_pointer: bool,
    frames: u32,
    uniform: u32,
    size: (u32, u32),
}

impl LiveScreen {
    fn new(app: &AppHandle, display: DisplayInfo, region: Region, with_pointer: bool) -> Self {
        Self {
            app: app.clone(),
            display,
            region,
            with_pointer,
            frames: 0,
            uniform: 0,
            size: (0, 0),
        }
    }

    fn note(&mut self, frame: &RgbaImage) {
        let uniform = is_uniform(frame);
        self.frames += 1;
        self.uniform += u32::from(uniform);
        if self.size != frame.dimensions() {
            self.size = frame.dimensions();
            #[cfg(target_os = "macos")]
            let layout = capture_core::last_pixel_layout();
            #[cfg(not(target_os = "macos"))]
            let layout = "";
            crate::app_trace!(
                "frame {}: {}x{} {layout}, uniform: {uniform}",
                self.frames,
                self.size.0,
                self.size.1
            );
        }
    }
}

impl Drop for LiveScreen {
    fn drop(&mut self) {
        crate::app_trace!("{} frames, {} of a single colour", self.frames, self.uniform);
    }
}

impl Screen for LiveScreen {
    fn grab(&mut self) -> Result<RgbaImage, String> {
        // Recordings outlast the limit after which a session counts as abandoned.
        capture_session::keep_alive();
        let mut frame = self
            .app
            .state::<AppState>()
            .provider
            .capture_region_rgba(self.display.id, self.region)
            .map_err(|error| error.to_string())?;
        self.note(&frame);
        if self.with_pointer {
            draw_pointer(&self.app, &mut frame, &self.display, self.region);
        }
        Ok(frame)
    }

    fn allowed(&mut self) -> bool {
        capture_session::keep_alive();
        crate::commands::permissions::capture_allowed(&self.app)
    }

    fn report(&mut self, update: &mut dyn FnMut(&mut Progress)) {
        report(&self.app, |progress| update(progress));
    }
}

fn is_uniform(frame: &RgbaImage) -> bool {
    let mut pixels = frame.as_raw().chunks_exact(4);
    let first = pixels.next();
    pixels.all(|pixel| Some(pixel) == first)
}

fn permission_error() -> String {
    app_error("macosPermissionRequired")
}

/// Without the permission macOS reports no error: it hands out the wallpaper and nothing
/// else. The only way to keep that out of a recording is to ask again while it runs.
struct PermissionWatch {
    next: Instant,
}

impl PermissionWatch {
    fn new() -> Self {
        Self {
            next: Instant::now() + PERMISSION_INTERVAL,
        }
    }

    fn check(&mut self, screen: &mut impl Screen) -> Result<(), String> {
        if Instant::now() < self.next {
            return Ok(());
        }
        self.check_now(screen)
    }

    fn check_now(&mut self, screen: &mut impl Screen) -> Result<(), String> {
        let allowed = screen.allowed();
        self.next = Instant::now() + PERMISSION_INTERVAL;
        if allowed {
            return Ok(());
        }
        crate::app_warn!("the screen recording permission went away");
        Err(permission_error())
    }
}

/// Sleeps until `next`, then schedules the following tick. A slow tick is not caught up.
fn pace(next: &mut Instant, interval: Duration) {
    let now = Instant::now();
    if *next > now {
        std::thread::sleep(*next - now);
    }
    *next = (*next + interval).max(Instant::now());
}

fn record_scroll(
    screen: &mut impl Screen,
    control: &Control,
) -> Result<Option<RgbaImage>, String> {
    let mut stitcher = ScrollStitcher::new(screen.grab()?);
    let mut permission = PermissionWatch::new();
    let started = Instant::now();
    let mut next = Instant::now();
    let mut misses = 0u32;
    let mut rejected = 0u32;

    loop {
        if control.cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }
        permission.check(screen)?;
        // One more frame after "Done" picks up the last stretch of a fast scroll.
        let last = control.finish.load(Ordering::SeqCst) || started.elapsed() > SCROLL_MAX_DURATION;

        let outcome = stitcher.push(&screen.grab()?);
        if outcome == PushOutcome::NoOverlap {
            misses += 1;
            rejected += 1;
        } else {
            misses = 0;
        }
        let done = last || outcome == PushOutcome::Full;
        screen.report(&mut |progress| {
            progress.elapsed_ms = started.elapsed().as_millis() as u64;
            progress.height = stitcher.height();
            progress.lost = misses >= LOST_AFTER;
            if done {
                progress.phase = Phase::Finishing;
            }
        });
        if done {
            permission.check_now(screen)?;
            crate::app_trace!(
                "stitched {}x{}, {rejected} frames without overlap",
                stitcher.width(),
                stitcher.height()
            );
            return Ok(Some(stitcher.into_image()));
        }
        pace(&mut next, SCROLL_FRAME_INTERVAL);
    }
}

fn record_gif(
    app: &AppHandle,
    control: &Control,
    display: DisplayInfo,
    region: Region,
) -> Result<Option<SavedCapture>, String> {
    let mut screen = LiveScreen::new(app, display, region, true);
    if !wait_for_start(&mut screen, control)? {
        return Ok(None);
    }

    let (width, height) = gif_dimensions(region.width, region.height);
    let save_directory = crate::shortcuts::setting(app, |settings| settings.save_directory.clone());
    let (path, created_at) = library_file_path(&save_directory, "gif")?;
    if !write_gif(&mut screen, control, &path, width, height)? {
        return Ok(None);
    }

    Ok(Some(SavedCapture {
        id: uuid::Uuid::new_v4().to_string(),
        file_path: path.to_string_lossy().into_owned(),
        width,
        height,
        created_at,
        in_library: true,
        fresh: true,
    }))
}

/// Returns `false` if the user cancelled.
fn wait_for_start(screen: &mut impl Screen, control: &Control) -> Result<bool, String> {
    let mut permission = PermissionWatch::new();
    while !control.start.load(Ordering::SeqCst) {
        if control.cancel.load(Ordering::SeqCst) {
            return Ok(false);
        }
        permission.check(screen)?;
        capture_session::keep_alive();
        std::thread::sleep(Duration::from_millis(30));
    }
    permission.check_now(screen)?;
    Ok(true)
}

/// Records into `path`. Returns `false` if the user cancelled; then, and on any error,
/// there is no file.
fn write_gif(
    screen: &mut impl Screen,
    control: &Control,
    path: &Path,
    width: u32,
    height: u32,
) -> Result<bool, String> {
    // A half-written file must never look like a finished recording.
    let partial = path.with_extension("gif.part");
    let file = std::fs::File::create(&partial).map_err(|error| error.to_string())?;

    // Encoding runs beside the capture; the small queue keeps memory flat.
    let (frames, queue) = mpsc::sync_channel::<(RgbaImage, Duration)>(6);
    let writer = std::thread::spawn(move || -> Result<usize, String> {
        let mut gif = GifRecorder::new(std::io::BufWriter::new(file), width, height)
            .map_err(|error| error.to_string())?;
        let mut end = Duration::ZERO;
        for (frame, at) in queue {
            end = at + GIF_FRAME_INTERVAL;
            let frame = if frame.dimensions() == (width, height) {
                frame
            } else {
                image::imageops::thumbnail(&frame, width, height)
            };
            gif.push(frame, at).map_err(|error| error.to_string())?;
        }
        gif.finish(end).map_err(|error| error.to_string())
    });

    let captured = capture_gif_frames(screen, control, frames);
    let written = writer
        .join()
        .map_err(|_| app_error("gifNothingRecorded"))
        .and_then(|result| result);

    let keep = matches!(captured, Ok(true));
    if !keep || written.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    if !captured? {
        return Ok(false);
    }
    let frames = written?;
    std::fs::rename(&partial, path).map_err(|error| error.to_string())?;
    crate::app_trace!("GIF of {width}x{height} with {frames} frames");
    Ok(true)
}

/// Returns `false` if the user cancelled.
fn capture_gif_frames(
    screen: &mut impl Screen,
    control: &Control,
    frames: mpsc::SyncSender<(RgbaImage, Duration)>,
) -> Result<bool, String> {
    let mut permission = PermissionWatch::new();
    let started = Instant::now();
    let mut next = Instant::now();
    loop {
        if control.cancel.load(Ordering::SeqCst) {
            return Ok(false);
        }
        let at = started.elapsed();
        let done = control.finish.load(Ordering::SeqCst) || at >= GIF_MAX_DURATION;
        screen.report(&mut |progress| {
            progress.elapsed_ms = at.as_millis() as u64;
            progress.phase = if done {
                Phase::Finishing
            } else {
                Phase::Recording
            };
        });
        if done {
            permission.check_now(screen)?;
            return Ok(true);
        }
        permission.check(screen)?;

        if frames.send((screen.grab()?, at)).is_err() {
            // The writer stopped; its own error is the useful one.
            return Ok(true);
        }
        pace(&mut next, GIF_FRAME_INTERVAL);
    }
}

/// Window-server images leave the mouse pointer out, and a demo without it is hard to
/// follow.
#[cfg(target_os = "macos")]
fn draw_pointer(app: &AppHandle, frame: &mut RgbaImage, display: &DisplayInfo, region: Region) {
    let Some((x, y)) = display_geometry::cursor_point(app) else {
        return;
    };
    let x = x - display.x as f64 - region.x as f64;
    let y = y - display.y as f64 - region.y as f64;
    if x < -40.0 || y < -40.0 || x > region.width as f64 || y > region.height as f64 {
        return;
    }

    let (send, receive) = mpsc::channel();
    let _ = app.run_on_main_thread(move || {
        let _ = send.send(native::pointer_sprite());
    });
    let Ok(Some(sprite)) = receive.recv_timeout(Duration::from_millis(60)) else {
        return;
    };

    let pixels_per_point = frame.width() as f64 / region.width.max(1) as f64;
    let width = (sprite.width * pixels_per_point).round().max(1.0) as u32;
    let height = (width as f64 * sprite.image.height() as f64 / sprite.image.width().max(1) as f64)
        .round()
        .max(1.0) as u32;
    let pointer = image::imageops::resize(
        &sprite.image,
        width,
        height,
        image::imageops::FilterType::Triangle,
    );
    image::imageops::overlay(
        frame,
        &pointer,
        ((x - sprite.hot_x) * pixels_per_point).round() as i64,
        ((y - sprite.hot_y) * pixels_per_point).round() as i64,
    );
}

#[cfg(not(target_os = "macos"))]
fn draw_pointer(_: &AppHandle, _: &mut RgbaImage, _: &DisplayInfo, _: Region) {}

fn open_windows(app: &AppHandle, display: &DisplayInfo, region: Region) -> Result<(), String> {
    close_windows(app);
    let region = DesktopRect {
        x: display.x as f64 + region.x as f64,
        y: display.y as f64 + region.y as f64,
        width: region.width as f64,
        height: region.height as f64,
    };
    let screen = DesktopRect {
        x: display.x as f64,
        y: display.y as f64,
        width: display.width as f64,
        height: display.height as f64,
    };

    let build = |label: &str, route: &str, width: f64, height: f64| {
        WebviewWindowBuilder::new(app, label, WebviewUrl::App(route.into()))
            .title("Better Screenshoot")
            .inner_size(width, height)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .accept_first_mouse(true)
            // A region as large as the screen leaves the bar inside it.
            .content_protected(true)
            .shadow(false)
            .visible(false)
            .build()
            .map_err(|error| error.to_string())
    };

    let frame = build(
        FRAME_LABEL,
        "/recorder-frame",
        region.width + FRAME_MARGIN * 2.0,
        region.height + FRAME_MARGIN * 2.0,
    )?;
    let _ = frame.set_ignore_cursor_events(true);
    let _ = display_geometry::set_window_origin(
        &frame,
        region.x - FRAME_MARGIN,
        region.y - FRAME_MARGIN,
    );
    let _ = display_geometry::set_window_size(
        &frame,
        region.width + FRAME_MARGIN * 2.0,
        region.height + FRAME_MARGIN * 2.0,
    );

    let bar = build(BAR_LABEL, "/recorder", BAR_SIZE.0, BAR_SIZE.1)?;
    let (x, y) = bar_origin(region, screen);
    let _ = display_geometry::set_window_origin(&bar, x, y);
    let _ = display_geometry::set_window_size(&bar, BAR_SIZE.0, BAR_SIZE.1);

    for window in [&frame, &bar] {
        // Fading out, they would still be there for the next capture.
        native::disable_window_animation(window);
        native::raise_above_everything(window);
        let _ = window.show();
    }
    Ok(())
}

/// Below the region, above it when there is no room, and inside only as a last resort.
fn bar_origin(region: DesktopRect, screen: DesktopRect) -> (f64, f64) {
    const GAP: f64 = 12.0;
    const MENU_BAR: f64 = 38.0;
    let right = (screen.x + screen.width - BAR_SIZE.0 - GAP).max(screen.x);
    let x = (region.x + (region.width - BAR_SIZE.0) / 2.0)
        .clamp(screen.x + GAP.min(right - screen.x), right);

    let bottom = screen.y + screen.height;
    let below = region.y + region.height + GAP;
    let above = region.y - GAP - BAR_SIZE.1;
    let y = if below + BAR_SIZE.1 <= bottom {
        below
    } else if above >= screen.y + MENU_BAR {
        above
    } else {
        region.y + region.height - BAR_SIZE.1 - GAP * 2.0
    };
    (x, y)
}

fn close_windows(app: &AppHandle) {
    for label in [BAR_LABEL, FRAME_LABEL] {
        if let Some(window) = app.get_webview_window(label) {
            if let Err(error) = window.destroy() {
                crate::app_warn!("the {label} window could not be closed: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: DesktopRect = DesktopRect {
        x: 0.0,
        y: 0.0,
        width: 1728.0,
        height: 1117.0,
    };

    fn region(x: f64, y: f64, width: f64, height: f64) -> DesktopRect {
        DesktopRect {
            x,
            y,
            width,
            height,
        }
    }

    fn overlaps(origin: (f64, f64), region: DesktopRect) -> bool {
        origin.1 < region.y + region.height && origin.1 + BAR_SIZE.1 > region.y
    }

    #[test]
    fn the_bar_sits_below_the_region() {
        let region = region(400.0, 200.0, 600.0, 400.0);
        assert_eq!(bar_origin(region, SCREEN), (500.0, 612.0));
    }

    #[test]
    fn the_bar_moves_above_when_there_is_no_room_below() {
        let region = region(400.0, 500.0, 600.0, 617.0);
        let origin = bar_origin(region, SCREEN);
        assert!(!overlaps(origin, region));
    }

    #[test]
    fn a_full_screen_region_keeps_the_bar_reachable() {
        let (x, y) = bar_origin(SCREEN, SCREEN);
        assert!(x >= 0.0 && x + BAR_SIZE.0 <= SCREEN.width);
        assert!(y >= 0.0 && y + BAR_SIZE.1 <= SCREEN.height);
    }

    #[test]
    fn a_region_at_the_edge_keeps_the_bar_on_screen() {
        let (x, _) = bar_origin(region(1700.0, 100.0, 28.0, 100.0), SCREEN);
        assert!(x + BAR_SIZE.0 <= SCREEN.width);
    }

    /// A screen whose permission is taken away after a number of checks.
    struct FakeScreen {
        checks_allowed: u32,
        grabs: u32,
        /// Presses "Done" at this grab.
        finish_at: Option<(u32, Arc<Control>)>,
    }

    impl Screen for FakeScreen {
        fn grab(&mut self) -> Result<RgbaImage, String> {
            self.grabs += 1;
            if let Some((at, control)) = &self.finish_at {
                if self.grabs >= *at {
                    control.finish.store(true, Ordering::SeqCst);
                }
            }
            let shade = self.grabs as u8;
            Ok(RgbaImage::from_fn(40, 30, |x, y| {
                image::Rgba([x as u8 * 5, y as u8 * 7, shade, 255])
            }))
        }

        fn allowed(&mut self) -> bool {
            if self.checks_allowed == 0 {
                return false;
            }
            self.checks_allowed -= 1;
            true
        }

        fn report(&mut self, _: &mut dyn FnMut(&mut Progress)) {}
    }

    fn losing_permission(checks_allowed: u32) -> FakeScreen {
        FakeScreen {
            checks_allowed,
            grabs: 0,
            finish_at: None,
        }
    }

    fn temp_gif() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bs-gif-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("a.gif")
    }

    fn files_beside(path: &Path) -> usize {
        std::fs::read_dir(path.parent().unwrap()).unwrap().count()
    }

    #[test]
    fn a_gif_stops_and_leaves_no_file_when_the_permission_goes_away() {
        let path = temp_gif();
        let result = write_gif(&mut losing_permission(0), &Control::default(), &path, 40, 30);
        assert_eq!(result, Err(permission_error()));
        assert_eq!(files_beside(&path), 0);
    }

    #[test]
    fn a_permission_lost_just_before_stopping_still_counts() {
        let control = Arc::new(Control::default());
        let mut screen = losing_permission(0);
        screen.finish_at = Some((2, control.clone()));
        let path = temp_gif();
        let result = write_gif(&mut screen, &control, &path, 40, 30);
        assert_eq!(result, Err(permission_error()));
        assert_eq!(files_beside(&path), 0);

        let control = Arc::new(Control::default());
        let mut screen = losing_permission(0);
        screen.finish_at = Some((2, control.clone()));
        assert_eq!(record_scroll(&mut screen, &control), Err(permission_error()));
    }

    #[test]
    fn a_scroll_stops_when_the_permission_goes_away() {
        let mut screen = losing_permission(1);
        let result = record_scroll(&mut screen, &Control::default());
        assert_eq!(result, Err(permission_error()));
    }

    #[test]
    fn a_gif_does_not_start_without_permission() {
        let control = Control::default();
        control.start.store(true, Ordering::SeqCst);
        let mut screen = losing_permission(0);
        assert_eq!(wait_for_start(&mut screen, &control), Err(permission_error()));
        assert_eq!(screen.grabs, 0);
    }

    #[test]
    fn a_gif_with_permission_is_saved() {
        let control = Arc::new(Control::default());
        let mut screen = losing_permission(u32::MAX);
        screen.finish_at = Some((3, control.clone()));
        let path = temp_gif();
        assert_eq!(write_gif(&mut screen, &control, &path, 40, 30), Ok(true));
        assert!(path.exists());
        assert_eq!(files_beside(&path), 1);
    }
}
