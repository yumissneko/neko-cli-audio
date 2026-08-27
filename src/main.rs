use std::env;
use std::process::Command;

fn main() {
    let command : Option<String> = env::args().nth(1);
    let arg : Option<String> = env::args().nth(2);
    
    match command {
        Some(cmd) => {
            match cmd.as_str() {
                "play" => match arg {
                    Some(query) => {
                        println!("neko is playing {query}");
                        let search_term = format!("ytsearch1:{}", query);
                        let process = Command::new("mpv")
                        .arg(&search_term)
                        .arg("--ytdl-format=bestaudio")
                        .arg("--no-video")
                        .status();
                        match process {
                            Ok(_) => println!("mpv started"),
                            Err(e) => println!("{e}"),
                        }
                    }
                    None => println!("Usage: neko play <query> "),
                },
                "search" => match arg {
                    Some(query) => {
                        println!("searching for {query}");
                        let process = Command::new("yt-dlp").arg(&query).output();
                        match process {
                            Ok(_) => println!("yt-dlp is searching for {query}"),
                            Err(e) => println!("{e}"),
                        }
                    }
                    None => println!("Usage: neko search <query> "),
                },
                _ => println!("ask for ?help"),
            }
        }
        None => println!("ask for ?help"),
    }
}