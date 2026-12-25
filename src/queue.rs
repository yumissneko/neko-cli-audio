use std::collections::VecDeque;

/// A queued or playable track with optional resolved YouTube metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    pub id: Option<String>,
    pub title: String,
    pub query: String,
    pub is_autoplay: bool,
}

impl Track {
    /// Creates a user-queued track from a raw search query or URL.
    pub fn from_query(query: String) -> Self {
        Self {
            id: None,
            title: query.clone(),
            query,
            is_autoplay: false,
        }
    }

    /// Creates an autoplay track from a resolved YouTube video ID and title.
    pub fn resolved_autoplay(id: String, title: String) -> Self {
        let url = format!("https://www.youtube.com/watch?v={id}");
        Self {
            id: Some(id),
            title,
            query: url,
            is_autoplay: true,
        }
    }

    /// Returns the argument to pass to `yt-dlp` when streaming this track.
    pub fn playback_target(&self) -> String {
        if let Some(id) = &self.id {
            format!("https://www.youtube.com/watch?v={id}")
        } else if self.query.starts_with("http://") || self.query.starts_with("https://") {
            self.query.clone()
        } else {
            format!("ytsearch1:{}", self.query)
        }
    }
}

/// Thread-safe-compatible FIFO song queue backing the player and TUI list.
pub struct Queue {
    songs: VecDeque<Track>,
}

impl Queue {
    /// Creates an empty playback queue.
    pub fn new() -> Self {
        Queue {
            songs: VecDeque::new(),
        }
    }

    /// Enqueues a song query at the back of the queue.
    pub fn add(&mut self, song: String) {
        self.songs.push_back(Track::from_query(song));
    }

    /// Enqueues a track at the back of the queue.
    pub fn add_track(&mut self, track: Track) {
        self.songs.push_back(track);
    }

    /// Pops and returns the next track to play, if any.
    pub fn get_next(&mut self) -> Option<Track> {
        self.songs.pop_front()
    }

    /// Removes the track at `index` (0-based), returning it if in bounds.
    pub fn remove(&mut self, index: usize) -> Option<Track> {
        self.songs.remove(index)
    }

    /// Clears all pending songs and returns how many were removed.
    pub fn clear(&mut self) -> usize {
        let count = self.songs.len();
        self.songs.clear();
        count
    }

    /// Returns a snapshot of queued tracks in playback order.
    pub fn items(&self) -> Vec<Track> {
        self.songs.iter().cloned().collect()
    }

    /// Returns the number of queued songs.
    pub fn len(&self) -> usize {
        self.songs.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_playback_target_prefers_resolved_id() {
        let mut track = Track::from_query("some song".to_string());
        assert_eq!(track.playback_target(), "ytsearch1:some song");

        track.id = Some("dQw4w9WgXcQ".to_string());
        assert_eq!(
            track.playback_target(),
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        );
    }

    #[test]
    fn track_playback_target_preserves_direct_url() {
        let track = Track::from_query("https://www.youtube.com/watch?v=abc123".to_string());
        assert_eq!(
            track.playback_target(),
            "https://www.youtube.com/watch?v=abc123"
        );
    }

    #[test]
    fn queue_preserves_fifo_order_and_autoplay_flag() {
        let mut q = Queue::new();
        q.add("user query".to_string());
        q.add_track(Track::resolved_autoplay(
            "id123".to_string(),
            "Related Song".to_string(),
        ));

        assert_eq!(q.len(), 2);
        let first = q.get_next().unwrap();
        assert!(!first.is_autoplay);
        assert_eq!(first.title, "user query");

        let second = q.get_next().unwrap();
        assert!(second.is_autoplay);
        assert_eq!(second.id.as_deref(), Some("id123"));
        assert_eq!(second.title, "Related Song");
    }
}
