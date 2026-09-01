use std::env;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::thread;
mod player;
mod queue;

fn main() {
    let command : Option<String> = env::args().nth(1);
    let arg : Option<String> = env::args().nth(2);
    match command {
        Some(cmd) => {
            match cmd.as_str() {
                "help" => {
                    println!("will add documentation here, later");
                }
                _ => println!("ask for <help>"),
            }
        }
        None => {
            println!("Welcome to Neko! A CLI audio player");
            let queue = Arc::new(Mutex::new(queue::Queue::new()));
            let player_queue = Arc::clone(&queue);
            let skip_flag = Arc::new(Mutex::new(false));
            let player_skip = Arc::clone(&skip_flag);
            let current_song : Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
            let player_current = Arc::clone(&current_song);
            thread::spawn(move || {
                loop {
                    let mut song_to_play = None;
                    {
                        let mut q = player_queue.lock().unwrap();
                        song_to_play = q.get_next();
                    }
                    if let Some(song) = song_to_play {
                        *player_current.lock().unwrap() = Some(song.clone());
                        player::stream_audio(song, &player_skip);
                        *player_current.lock().unwrap() = None;
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                }
            });
            loop {
                {
                    let current = current_song.lock().unwrap();
                    if let Some(song) = &*current {
                        print!("neko [Playing : {}]> ", song);
                    } else {
                        print!("neko> ");
                    }
                }
                io::stdout().flush().unwrap();
                let mut input = String::new();
                io::stdin().read_line(&mut input).unwrap();
                let command = input.trim();
                if command == "quit" {
                    println!("Goodbye!");
                    break;
                }
                else if command.starts_with("add ") {
                    let query = command[4..].trim().to_string();
                    let mut q = queue.lock().unwrap();
                    q.add(query);
                }
                else if command == "list" {
                    let q = queue.lock().unwrap();
                    q.list();
                }
                else if command == "skip" {
                    let mut skip = skip_flag.lock().unwrap();
                    *skip = true;
                }
                else if command == "pause" {
                    if let Ok(mut pipe) = std::fs::OpenOptions::new().write(true).open(r"\\.\pipe\neko-mpv") {
                        let _ = pipe.write_all(b"{\"command\": [\"set_property\", \"pause\", true]}\n");
                        println!("Paused");
                    } else {
                        println!("Failed to connect to player");
                    }
                }
                else if command == "resume" {
                    if let Ok(mut pipe) = std::fs::OpenOptions::new()
                        .write(true)
                        .open(r"\\.\pipe\neko-mpv") {
                        let _ = pipe.write_all(
                            b"{\"command\": [\"set_property\", \"pause\", false]}\n"
                        );
                        println!("Resumed");
                    } else {
                        println!("Failed to connect to player");
                    }
                }
                else {
                    println!("Usage: neko <command> [args]");
                }
            }
        },
    }
}    