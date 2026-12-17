//! A small local log, so a capture that went wrong on someone's Mac leaves a trace.
//!
//! It holds timings, sizes, permission states and error texts. Never image content,
//! window titles or file names: the home folder is cut out of error texts in case one
//! slips in. Nothing is sent anywhere.

use std::fmt::Arguments;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const FILE_NAME: &str = "better-screenshoot.log";
const PREVIOUS_NAME: &str = "better-screenshoot.previous.log";
/// With the previous file, the log never takes more than twice this.
const MAX_BYTES: u64 = 256 * 1024;
/// Longest line kept. Errors of other libraries can be very long.
const MAX_LINE: usize = 600;

static LOG: OnceLock<Mutex<PathBuf>> = OnceLock::new();

/// Starts logging into `dir`. Until then, and if the folder cannot be made, nothing is kept.
pub fn init(dir: PathBuf) {
    if fs::create_dir_all(&dir).is_ok() {
        let _ = LOG.set(Mutex::new(dir));
    }
}

pub fn write(level: &str, message: Arguments<'_>) {
    let Some(log) = LOG.get() else {
        return;
    };
    let dir = log.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    append(&dir, level, &message.to_string(), dirs::home_dir().as_deref());
}

fn append(dir: &Path, level: &str, message: &str, home: Option<&Path>) {
    let path = dir.join(FILE_NAME);
    if fs::metadata(&path).is_ok_and(|file| file.len() >= MAX_BYTES) {
        let _ = fs::rename(&path, dir.join(PREVIOUS_NAME));
    }
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) else {
        return;
    };
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
    let _ = writeln!(file, "{now} {level} {}", clean(message, home));
}

/// One line, of a bounded length, without the path of the user's home folder.
fn clean(message: &str, home: Option<&Path>) -> String {
    let mut text = message.replace(['\n', '\r'], " ");
    if let Some(home) = home.and_then(Path::to_str).filter(|home| home.len() > 1) {
        // What follows can name the user's own folders too.
        while let Some(start) = text.find(home) {
            let end = text[start..]
                .find(['"', '\'', ')', ':'])
                .map_or(text.len(), |length| start + length);
            text.replace_range(start..end, "<path>");
        }
    }
    text.chars().take(MAX_LINE).collect()
}

#[macro_export]
macro_rules! app_trace {
    ($($t:tt)*) => {
        $crate::app_log::write("info", format_args!($($t)*))
    };
}

#[macro_export]
macro_rules! app_warn {
    ($($t:tt)*) => {
        $crate::app_log::write("warn", format_args!($($t)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_stays_small() {
        let dir = std::env::temp_dir().join(format!("bs-log-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let line = "x".repeat(500);
        for _ in 0..1_500 {
            append(&dir, "info", &line, None);
        }
        let sizes: Vec<u64> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().metadata().unwrap().len())
            .collect();
        assert_eq!(sizes.len(), 2);
        assert!(sizes.iter().all(|size| *size < MAX_BYTES + 1_000));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lines_have_no_personal_paths_and_do_not_break() {
        let home = Path::new("/Users/someone");
        assert_eq!(
            clean("open \"/Users/someone/My Secret/a.gif\": denied\nagain", Some(home)),
            "open \"<path>\": denied again"
        );
        assert_eq!(clean(&"é".repeat(2_000), None).chars().count(), MAX_LINE);
    }
}
