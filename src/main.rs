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
                        let search_term = format!("ytsearch1:{}", query);
                        let result = Command::new("yt-dlp")
                                .arg("--print")
                                .arg("%(webpage_url)s")
                                .arg(&search_term)
                                .output();
                        match result {
                            Ok(output) => {
                            let url = String::from_utf8_lossy(&output.stdout)
                            .trim()
                            .to_string();
                            println!("playing {}", url);
                            let play = Command::new("mpv.com")
                            .arg("--no-video")
                            .arg("--term-osd-bar")
                            .arg("--ytdl-format=bestaudio")
                            .arg(&url)
                            .spawn();
                            match play {
                                    Ok(_) => println!("Playing {}", query),
                                    Err(e) => println!("Failed to start mpv: {}", e),
                                }
                            }
                            Err(e) => {
                                println!("{}", e);
                            }
                        }
                    }
                    None => println!("Usage: neko play <query>"),
                }
                _ => println!("ask for ?help"),
            }
        }
        None => println!("ask for ?help"),
    }
}