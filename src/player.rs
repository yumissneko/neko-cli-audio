use std::collections::HashSet;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::queue::Track;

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
    pub autoplay: bool,
    pub last_video_id: Option<String>,
    pub played_ids: HashSet<String>,
    pub status: Option<StatusMessage>,
}

impl PlaybackState {
    pub fn new() -> Self {
        Self {
            current_song: None,
            is_paused: false,
            skip_requested: false,
            quit_requested: false,
            autoplay: true,
            last_video_id: None,
            played_ids: HashSet::new(),
            status: None,
        }
    }

    pub fn set_status(&mut self, msg: StatusMessage) {
        self.status = Some(msg);
    }
}

fn parse_track_line(line: &str) -> Option<(String, String)> {
    let (id, title) = line.split_once('\t')?;
    let id = id.trim();
    let title = title.trim();
    if id.is_empty() || title.is_empty() || id.chars().any(char::is_whitespace) {
        return None;
    }
    Some((id.to_string(), title.to_string()))
}

fn select_next_related(
    stdout: &str,
    seed_id: &str,
    excluded_ids: &HashSet<String>,
) -> Option<Track> {
    for line in stdout.lines() {
        let Some((id, title)) = parse_track_line(line) else {
            continue;
        };
        if id == seed_id || excluded_ids.contains(&id) {
            continue;
        }
        return Some(Track::resolved_autoplay(id, title));
    }
    None
}

/// Resolves a search query or URL to its YouTube `(video_id, title)` via `yt-dlp`.
pub fn resolve_track(query: &str) -> Result<(String, String), String> {
    let target = if query.starts_with("http://") || query.starts_with("https://") {
        query.to_string()
    } else {
        format!("ytsearch1:{query}")
    };

    let output = Command::new("yt-dlp")
        .arg("--no-playlist")
        .arg("--no-warnings")
        .arg("--print")
        .arg("%(id)s\t%(title)s")
        .arg(&target)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to start yt-dlp: {e}"))?;

    if !output.status.success() {
        return Err(format!("Could not resolve track: {query}"));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .find_map(parse_track_line)
        .ok_or_else(|| format!("No results found for: {query}"))
}

/// Fetches the next unplayed related track from YouTube's Mix playlist for `seed_id`.
pub fn fetch_related_track(
    seed_id: &str,
    excluded_ids: &HashSet<String>,
) -> Result<Option<Track>, String> {
    let mix_url = format!("https://www.youtube.com/watch?v={seed_id}&list=RD{seed_id}");
    let output = Command::new("yt-dlp")
        .arg("--flat-playlist")
        .arg("--playlist-end")
        .arg("25")
        .arg("--no-warnings")
        .arg("--print")
        .arg("%(id)s\t%(title)s")
        .arg(&mix_url)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to start yt-dlp: {e}"))?;

    if !output.status.success() {
        return Err("Failed to fetch related tracks from YouTube Mix".to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(select_next_related(&stdout, seed_id, excluded_ids))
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

/// Streams audio for `target` via `yt-dlp` piped into `mpv.exe`, watching `playback` for skip/quit.
pub fn stream_audio(target: &str, playback: &Arc<Mutex<PlaybackState>>) -> Result<(), String> {
    {
        let mut state = playback.lock().unwrap();
        state.skip_requested = false;
        state.is_paused = false;
    }

    let mut yt_dlp = Command::new("yt-dlp")
        .arg("--no-playlist")
        .arg("-f")
        .arg("bestaudio")
        .arg("-o")
        .arg("-")
        .arg(target)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_track_line_handles_valid_and_invalid_lines() {
        assert_eq!(
            parse_track_line("abc123\tMy Song - Artist"),
            Some(("abc123".to_string(), "My Song - Artist".to_string()))
        );
        assert_eq!(parse_track_line("missing_tab"), None);
        assert_eq!(parse_track_line("\tempty id"), None);
        assert_eq!(parse_track_line("id_only\t   "), None);
        assert_eq!(parse_track_line("bad id\ttitle"), None);
    }

    #[test]
    fn select_next_related_skips_seed_and_excluded_ids() {
        let stdout = "\
seed1\tSeed Song
played1\tAlready Played
fresh1\tNext Fresh Song
fresh2\tAnother Fresh Song
";
        let mut excluded = HashSet::new();
        excluded.insert("played1".to_string());

        let next = select_next_related(stdout, "seed1", &excluded).unwrap();
        assert_eq!(next.id.as_deref(), Some("fresh1"));
        assert_eq!(next.title, "Next Fresh Song");
        assert!(next.is_autoplay);
    }

    #[test]
    fn select_next_related_returns_none_when_exhausted() {
        let stdout = "seed1\tSeed Song\nplayed1\tAlready Played\n";
        let mut excluded = HashSet::new();
        excluded.insert("played1".to_string());

        assert!(select_next_related(stdout, "seed1", &excluded).is_none());
    }
}
