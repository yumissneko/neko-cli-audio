use std::env;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

mod player;
mod queue;
mod ui;

use player::{PlaybackState, StatusMessage};
use queue::Queue;
use ui::TuiApp;

const AUTOPLAY_RETRY_COOLDOWN: Duration = Duration::from_secs(5);

fn print_cli_help() {
    println!("\x1b[35;1m  /\\___/\\  \x1b[36;1mN E K O\x1b[0m \x1b[90m— Terminal Audio Player\x1b[0m");
    println!("\x1b[35m ( =^.^= ) \x1b[0mStream & queue YouTube audio via yt-dlp + MPV\n");
    println!("\x1b[33;1mUsage:\x1b[0m");
    println!("  \x1b[36mneko\x1b[0m          Launch interactive full-screen TUI");
    println!("  \x1b[36mneko help\x1b[0m     Show this help message\n");
    println!("\x1b[33;1mTUI Keybindings:\x1b[0m");
    println!("  \x1b[36ma\x1b[0m             Add a song to the queue");
    println!("  \x1b[36m:\x1b[0m             Open command prompt (add, pause, resume, skip, autoplay, remove, clear, quit)");
    println!("  \x1b[36mSpace\x1b[0m         Pause / resume playback");
    println!("  \x1b[36ms / n\x1b[0m         Skip current song");
    println!("  \x1b[36mr\x1b[0m             Toggle radio autoplay");
    println!("  \x1b[36m↑/↓ or j/k\x1b[0m    Navigate queue");
    println!("  \x1b[36md / Del\x1b[0m       Remove selected song from queue");
    println!("  \x1b[36mc\x1b[0m             Clear queue");
    println!("  \x1b[36m?\x1b[0m             Toggle help modal");
    println!("  \x1b[36mq\x1b[0m             Quit Neko");
}

fn main() {
    let command = env::args().nth(1);
    match command.as_deref() {
        Some("help") | Some("--help") | Some("-h") => {
            print_cli_help();
            return;
        }
        Some(other) => {
            eprintln!("\x1b[31;1mError:\x1b[0m Unknown argument '\x1b[33m{other}\x1b[0m'.");
            eprintln!("Run \x1b[36mneko\x1b[0m to open the terminal UI or \x1b[36mneko help\x1b[0m for usage.");
            std::process::exit(1);
        }
        None => {}
    }

    let queue = Arc::new(Mutex::new(Queue::new()));
    let playback = Arc::new(Mutex::new(PlaybackState::new()));

    let player_queue = Arc::clone(&queue);
    let player_playback = Arc::clone(&playback);

    let player_handle = thread::spawn(move || {
        let mut autoplay_retry_after: Option<Instant> = None;

        loop {
            if player_playback.lock().unwrap().quit_requested {
                break;
            }

            let song_to_play = {
                let mut q = player_queue.lock().unwrap();
                q.get_next()
            };

            if let Some(mut track) = song_to_play {
                autoplay_retry_after = None;

                if track.id.is_none() {
                    {
                        let mut state = player_playback.lock().unwrap();
                        state.current_song = Some(track.title.clone());
                        state.is_paused = false;
                        state.skip_requested = false;
                        state.set_status(StatusMessage::info(format!(
                            "Resolving: {}",
                            track.title
                        )));
                    }

                    match player::resolve_track(&track.query) {
                        Ok((id, title)) => {
                            track.id = Some(id);
                            track.title = title;
                        }
                        Err(err) => {
                            let mut state = player_playback.lock().unwrap();
                            state.current_song = None;
                            state.is_paused = false;
                            state.set_status(StatusMessage::error(err));
                            continue;
                        }
                    }

                    let abort = {
                        let mut state = player_playback.lock().unwrap();
                        if state.quit_requested {
                            true
                        } else if state.skip_requested {
                            state.skip_requested = false;
                            state.current_song = None;
                            state.is_paused = false;
                            true
                        } else {
                            false
                        }
                    };
                    if abort {
                        continue;
                    }
                }

                let target = track.playback_target();
                {
                    let mut state = player_playback.lock().unwrap();
                    state.current_song = Some(track.title.clone());
                    state.is_paused = false;
                    if let Some(ref id) = track.id {
                        state.last_video_id = Some(id.clone());
                        state.played_ids.insert(id.clone());
                    }
                    let prefix = if track.is_autoplay {
                        "Autoplaying"
                    } else {
                        "Streaming"
                    };
                    state.set_status(StatusMessage::info(format!("{prefix}: {}", track.title)));
                }

                let result = player::stream_audio(&target, &player_playback);

                {
                    let mut state = player_playback.lock().unwrap();
                    state.current_song = None;
                    state.is_paused = false;
                    if let Err(err) = result {
                        state.set_status(StatusMessage::error(err));
                    }
                }
            } else {
                let autoplay_seed = {
                    let state = player_playback.lock().unwrap();
                    if state.autoplay && !state.quit_requested {
                        state.last_video_id.clone()
                    } else {
                        None
                    }
                };

                let cooldown_active = autoplay_retry_after
                    .map(|t| Instant::now() < t)
                    .unwrap_or(false);

                if let (Some(seed_id), false) = (autoplay_seed, cooldown_active) {
                    let mut excluded_ids = {
                        let state = player_playback.lock().unwrap();
                        state.played_ids.clone()
                    };
                    {
                        let q = player_queue.lock().unwrap();
                        for item in q.items() {
                            if let Some(id) = item.id {
                                excluded_ids.insert(id);
                            }
                        }
                    }

                    {
                        let mut state = player_playback.lock().unwrap();
                        state.set_status(StatusMessage::info("Autoplay: finding next track..."));
                    }

                    match player::fetch_related_track(&seed_id, &excluded_ids) {
                        Ok(Some(next_track)) => {
                            let still_enabled = {
                                let state = player_playback.lock().unwrap();
                                state.autoplay && !state.quit_requested
                            };
                            if still_enabled {
                                let mut q = player_queue.lock().unwrap();
                                if q.len() == 0 {
                                    q.add_track(next_track);
                                    autoplay_retry_after = None;
                                    continue;
                                }
                            }
                        }
                        Ok(None) => {
                            let mut state = player_playback.lock().unwrap();
                            state.set_status(StatusMessage::info(
                                "Autoplay: no new related tracks found",
                            ));
                            autoplay_retry_after = Some(Instant::now() + AUTOPLAY_RETRY_COOLDOWN);
                        }
                        Err(err) => {
                            let mut state = player_playback.lock().unwrap();
                            state.set_status(StatusMessage::error(format!("Autoplay: {err}")));
                            autoplay_retry_after = Some(Instant::now() + AUTOPLAY_RETRY_COOLDOWN);
                        }
                    }
                }

                thread::sleep(Duration::from_millis(100));
            }
        }
    });

    let mut terminal = ratatui::init();
    let mut app = TuiApp::new(Arc::clone(&queue), Arc::clone(&playback));
    let ui_result = app.run(&mut terminal);
    ratatui::restore();

    playback.lock().unwrap().quit_requested = true;
    let _ = player_handle.join();

    if let Err(err) = ui_result {
        eprintln!("\x1b[31;1mTerminal UI error:\x1b[0m {err}");
        std::process::exit(1);
    }
}
