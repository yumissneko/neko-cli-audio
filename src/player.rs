use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Windows Named Pipe path exposed by MPV for JSON IPC commands.
pub const MPV_PIPE_PATH: &str = r"\\.\pipe\neko-mpv";

/// Severity level for status/feedback messages shown in the terminal UI.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatusLevel {
    Info,
    Success,
    Error,
}

/// A status message displayed in the TUI prompt/status panel.
#[derive(Clone)]
pub struct StatusMessage {
    pub level: StatusLevel,
    pub text: String,
}

impl StatusMessage {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            level: StatusLevel::Info,
            text: text.into(),
        }
    }

    pub fn success(text: impl Into<String>) -> Self {
        Self {
            level: StatusLevel::Success,
            text: text.into(),
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            level: StatusLevel::Error,
            text: text.into(),
        }
    }
}

/// Shared playback state coordinated between the player thread and TUI thread.
pub struct PlaybackState {
    pub current_song: Option<String>,
    pub is_paused: bool,
    pub skip_requested: bool,
    pub quit_requested: bool,
    pub status: Option<StatusMessage>,
}

impl PlaybackState {
    pub fn new() -> Self {
        Self {
            current_song: None,
            is_paused: false,
            skip_requested: false,
            quit_requested: false,
            status: None,
        }
    }

    pub fn set_status(&mut self, msg: StatusMessage) {
        self.status = Some(msg);
    }
}

/// Sends a JSON IPC pause/resume command to the running MPV instance.
pub fn set_paused(paused: bool) -> Result<(), String> {
    let mut pipe = std::fs::OpenOptions::new()
        .write(true)
        .open(MPV_PIPE_PATH)
        .map_err(|_| "Failed to connect to MPV player".to_string())?;

    let payload = if paused {
        b"{\"command\": [\"set_property\", \"pause\", true]}\n".as_slice()
    } else {
        b"{\"command\": [\"set_property\", \"pause\", false]}\n".as_slice()
    };

    pipe.write_all(payload)
        .map_err(|e| format!("Failed to send IPC command to MPV: {e}"))
}

/// Streams audio for `query` via `yt-dlp` piped into `mpv.exe`, watching `playback` for skip/quit.
pub fn stream_audio(query: String, playback: &Arc<Mutex<PlaybackState>>) -> Result<(), String> {
    {
        let mut state = playback.lock().unwrap();
        state.skip_requested = false;
        state.is_paused = false;
    }

    let search_term = format!("ytsearch1:{}", query);
    let mut yt_dlp = Command::new("yt-dlp")
        .arg("-f")
        .arg("bestaudio")
        .arg("-o")
        .arg("-")
        .arg(&search_term)
        .arg("--quiet")
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start yt-dlp: {e}"))?;

    let yt_stdout = match yt_dlp.stdout.take() {
        Some(stdout) => stdout,
        None => {
            let _ = yt_dlp.kill();
            let _ = yt_dlp.wait();
            return Err("Failed to capture yt-dlp audio stream".to_string());
        }
    };

    let mut mpv = match Command::new("mpv.exe")
        .arg("--no-video")
        .arg("--really-quiet")
        .arg(format!("--input-ipc-server={MPV_PIPE_PATH}"))
        .arg("-")
        .stdin(yt_stdout)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            let _ = yt_dlp.kill();
            let _ = yt_dlp.wait();
            return Err(format!("Failed to start mpv.exe: {e}"));
        }
    };

    loop {
        match mpv.try_wait() {
            Ok(Some(_)) => {
                let _ = yt_dlp.wait();
                break;
            }
            Ok(None) => {}
            Err(e) => {
                let _ = mpv.kill();
                let _ = mpv.wait();
                let _ = yt_dlp.kill();
                let _ = yt_dlp.wait();
                return Err(format!("Error monitoring mpv playback: {e}"));
            }
        }

        let should_stop = {
            let mut state = playback.lock().unwrap();
            if state.quit_requested {
                true
            } else if state.skip_requested {
                state.skip_requested = false;
                true
            } else {
                false
            }
        };

        if should_stop {
            let _ = mpv.kill();
            let _ = mpv.wait();
            let _ = yt_dlp.kill();
            let _ = yt_dlp.wait();
            break;
        }

        thread::sleep(Duration::from_millis(100));
    }

    Ok(())
}
