use std::collections::VecDeque;

/// Thread-safe-compatible FIFO song queue backing the player and TUI list.
pub struct Queue {
    songs: VecDeque<String>,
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
        self.songs.push_back(song);
    }

    /// Pops and returns the next song query to play, if any.
    pub fn get_next(&mut self) -> Option<String> {
        self.songs.pop_front()
    }

    /// Removes the song at `index` (0-based), returning it if in bounds.
    pub fn remove(&mut self, index: usize) -> Option<String> {
        self.songs.remove(index)
    }

    /// Clears all pending songs and returns how many were removed.
    pub fn clear(&mut self) -> usize {
        let count = self.songs.len();
        self.songs.clear();
        count
    }

    /// Returns a snapshot of queued song queries in playback order.
    pub fn items(&self) -> Vec<String> {
        self.songs.iter().cloned().collect()
    }

    /// Returns the number of queued songs.
    pub fn len(&self) -> usize {
        self.songs.len()
    }
}
