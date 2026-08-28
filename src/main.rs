use std::env;
mod player;

fn main() {
    let command : Option<String> = env::args().nth(1);
    let arg : Option<String> = env::args().nth(2);
    match command {
        Some(cmd) => {
            match cmd.as_str() {
                "play" => match arg {
                    Some(query) => {
                        player::stream_audio(&query);
                    }
                    None => println!("Usage: neko play <query>"),
                }
                _ => println!("ask for ?help"),
            }
        }
        None => println!("ask for ?help"),
    }
}