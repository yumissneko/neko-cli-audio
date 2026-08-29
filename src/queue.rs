use std::collections::VecDeque;

pub struct Queue {
    songs : VecDeque<String>,
}

impl Queue {
    pub fn new() -> Self {
        Queue {
            songs: VecDeque::new(),
        }
    }
    pub fn add(&mut self, song: String) {
        self.songs.push_back(song);
    }
    pub fn get_next(&mut self) -> Option<String> {
        self.songs.pop_front()
    }
    pub fn list(&self) {
        for (i, song) in self.songs.iter().enumerate() {
            println!("{} : {}", i + 1, song);
        }
    }
}