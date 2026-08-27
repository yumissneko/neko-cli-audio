use std::env;
use std::process::{Command, Stdio};

fn main() {
    let command : Option<String> = env::args().nth(1);
    let arg : Option<String> = env::args().nth(2);
    match command {
        Some(cmd) => {
            match cmd.as_str() {
                "play" => match arg {
                    Some(query) => {
                        let search_term = format!("ytsearch1:{}", query);
                        //yt-dlp -f bestaudio -o - "ytsearch1:24songs" | mpv.com --no-video --term-osd-bar -
                        let mut yt_dlp = Command::new("yt-dlp")
                        .arg("-f").arg("bestaudio").arg("-o").arg("-")
                        .arg(&search_term)
                        .stdout(Stdio::piped()).spawn()
                        .expect("Failed to start yt-dlp service");

                        let mut mpv = Command::new("mpv.com")
                        .arg("--no-video")
                        .arg("--term-osd-bar")
                        .arg("-")
                        .stdin(yt_dlp.stdout.take().unwrap()).spawn()
                        .expect("Failed to start mpv service");

                        mpv.wait().unwrap();
                    }
                    None => println!("Usage: neko play <query>"),
                }
                _ => println!("ask for ?help"),
            }
        }
        None => println!("ask for ?help"),
    }
}