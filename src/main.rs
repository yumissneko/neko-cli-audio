use std::env;
use std::io::{self, Write};
use std::thread;
mod player;

fn main() {
    let command : Option<String> = env::args().nth(1);
    let arg : Option<String> = env::args().nth(2);
    match command {
        Some(cmd) => {
            match cmd.as_str() {
                "play" => match arg {
                    Some(query) => {
                        player::stream_audio(query);
                    }
                    None => println!("Usage: neko play <query>"),
                }
                _ => println!("ask for ?help"),
            }
        }
        None => {
            println!("Welcome to Neko! A CLI audio player");
            loop {
                print!("neko> ");
                io::stdout().flush().unwrap();
                let mut input = String::new();
                io::stdin().read_line(&mut input).unwrap();
                let command = input.trim();
                if command == "quit" {
                    println!("Goodbye!");
                    break;
                }
                else if command.starts_with("play ") {
                    let query = command[5..].trim().to_string();
                    thread::spawn(move || {
                        player::stream_audio(query);
                    });
                }
                else {
                    println!("Usage: neko <command> [args]");
                }
            }
        },
    }
}