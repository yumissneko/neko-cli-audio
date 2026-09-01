use std::process::{ Command, Stdio };
use std::sync::{Arc, Mutex};
use std::time;
use std::thread;

pub fn stream_audio(query: String, skip_flag : &Arc<Mutex<bool>>) {
    *skip_flag.lock().unwrap() = false;
    let search_term = format!("ytsearch1:{}", query);
    //yt-dlp -f bestaudio -o - "ytsearch1:24songs" | mpv.com --no-video --term-osd-bar -
    let mut yt_dlp = Command::new("yt-dlp")
                    .arg("-f").arg("bestaudio").arg("-o").arg("-")
                    .arg(&search_term)
                    .arg("--quiet")
                    .stderr(Stdio::null())
                    .stdout(Stdio::piped()).spawn()
                    .expect("Failed to start yt-dlp service");

    let mut mpv = Command::new("mpv.exe")
                    .arg("--no-video")
                    .arg("--really-quiet")
                    .arg(r"--input-ipc-server=\\.\pipe\neko-mpv")
                    .arg("-")
                    .stdin(yt_dlp.stdout.take().unwrap()).spawn()
                    .expect("Failed to start mpv service");
    loop {
        if let Some(_) = mpv.try_wait().unwrap() {
            break;
        }
        let should_skip = {
            let mut skip = skip_flag.lock().unwrap();
            if *skip {
                *skip = false;
                true
            } else {
                false
            }
        };

        if should_skip {
            mpv.kill().unwrap();
            break;
        }
        thread::sleep(time::Duration::from_millis(100));
    }

}