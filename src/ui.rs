use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap,
};
use ratatui::{DefaultTerminal, Frame};

use crate::player::{self, PlaybackState, StatusLevel, StatusMessage};
use crate::queue::{Queue, Track};

#[derive(Clone, Copy, PartialEq, Eq)]
enum InputMode {
    Normal,
    Adding,
    Command,
}

/// Interactive terminal UI state and event loop for Neko.
pub struct TuiApp {
    queue: Arc<Mutex<Queue>>,
    playback: Arc<Mutex<PlaybackState>>,
    mode: InputMode,
    input: String,
    list_state: ListState,
    show_help: bool,
    should_quit: bool,
}

impl TuiApp {
    pub fn new(queue: Arc<Mutex<Queue>>, playback: Arc<Mutex<PlaybackState>>) -> Self {
        Self {
            queue,
            playback,
            mode: InputMode::Normal,
            input: String::new(),
            list_state: ListState::default(),
            show_help: false,
            should_quit: false,
        }
    }

    /// Runs the full-screen ratatui event and render loop until the user quits.
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.should_quit {
            self.sync_selection();
            terminal.draw(|frame| self.render(frame))?;

            if event::poll(Duration::from_millis(100))? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        self.handle_key(key);
                    }
                }
            }
        }
        Ok(())
    }

    fn sync_selection(&mut self) {
        let len = self.queue.lock().unwrap().len();
        if len == 0 {
            self.list_state.select(None);
        } else {
            let selected = self.list_state.selected().unwrap_or(0).min(len - 1);
            self.list_state.select(Some(selected));
        }
    }

    fn set_status(&self, msg: StatusMessage) {
        self.playback.lock().unwrap().set_status(msg);
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.request_quit();
            return;
        }

        if self.show_help {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Enter => {
                    self.show_help = false;
                }
                _ => {}
            }
            return;
        }

        match self.mode {
            InputMode::Normal => self.handle_normal_key(key),
            InputMode::Adding | InputMode::Command => self.handle_input_key(key),
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.request_quit(),
            KeyCode::Char('?') => self.show_help = true,
            KeyCode::Char('a') => {
                self.mode = InputMode::Adding;
                self.input.clear();
            }
            KeyCode::Char(':') => {
                self.mode = InputMode::Command;
                self.input.clear();
            }
            KeyCode::Char(' ') => self.toggle_pause(),
            KeyCode::Char('s') | KeyCode::Char('n') => self.skip_current(),
            KeyCode::Char('r') => self.toggle_autoplay(),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Char('d') | KeyCode::Delete => self.remove_selected(),
            KeyCode::Char('c') => self.clear_queue(),
            _ => {}
        }
    }

    fn handle_input_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u') {
            self.input.clear();
            return;
        }

        match key.code {
            KeyCode::Esc => {
                self.input.clear();
                self.mode = InputMode::Normal;
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Enter => {
                let submitted = std::mem::take(&mut self.input);
                let mode = self.mode;
                self.mode = InputMode::Normal;
                match mode {
                    InputMode::Adding => self.enqueue_song(submitted.trim()),
                    InputMode::Command => self.execute_command(submitted.trim()),
                    InputMode::Normal => {}
                }
            }
            KeyCode::Char(c) => {
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT)
                {
                    self.input.push(c);
                }
            }
            _ => {}
        }
    }

    fn request_quit(&mut self) {
        self.playback.lock().unwrap().quit_requested = true;
        self.should_quit = true;
    }

    fn enqueue_song(&mut self, query: &str) {
        if query.is_empty() {
            self.set_status(StatusMessage::error("Song query cannot be empty"));
            return;
        }
        self.queue.lock().unwrap().add(query.to_string());
        self.set_status(StatusMessage::success(format!("Added to queue: {query}")));
    }

    fn toggle_pause(&self) {
        let (is_playing, is_paused) = {
            let state = self.playback.lock().unwrap();
            (state.current_song.is_some(), state.is_paused)
        };

        if !is_playing {
            self.set_status(StatusMessage::error("Nothing is currently playing"));
            return;
        }

        let target_pause = !is_paused;
        match player::set_paused(target_pause) {
            Ok(()) => {
                let mut state = self.playback.lock().unwrap();
                state.is_paused = target_pause;
                state.set_status(if target_pause {
                    StatusMessage::info("Playback paused")
                } else {
                    StatusMessage::success("Playback resumed")
                });
            }
            Err(err) => self.set_status(StatusMessage::error(err)),
        }
    }

    fn set_pause_explicit(&self, paused: bool) {
        let is_playing = self.playback.lock().unwrap().current_song.is_some();
        if !is_playing {
            self.set_status(StatusMessage::error("Nothing is currently playing"));
            return;
        }

        match player::set_paused(paused) {
            Ok(()) => {
                let mut state = self.playback.lock().unwrap();
                state.is_paused = paused;
                state.set_status(if paused {
                    StatusMessage::info("Playback paused")
                } else {
                    StatusMessage::success("Playback resumed")
                });
            }
            Err(err) => self.set_status(StatusMessage::error(err)),
        }
    }

    fn skip_current(&self) {
        let mut state = self.playback.lock().unwrap();
        if let Some(song) = &state.current_song {
            let name = song.clone();
            state.skip_requested = true;
            state.set_status(StatusMessage::info(format!("Skipped: {name}")));
        } else {
            state.set_status(StatusMessage::error("Nothing is currently playing to skip"));
        }
    }

    fn toggle_autoplay(&self) {
        let mut state = self.playback.lock().unwrap();
        state.autoplay = !state.autoplay;
        let msg = if state.autoplay {
            StatusMessage::success("Autoplay enabled")
        } else {
            StatusMessage::info("Autoplay disabled")
        };
        state.set_status(msg);
    }

    fn set_autoplay(&self, enabled: bool) {
        let mut state = self.playback.lock().unwrap();
        state.autoplay = enabled;
        let msg = if enabled {
            StatusMessage::success("Autoplay enabled")
        } else {
            StatusMessage::info("Autoplay disabled")
        };
        state.set_status(msg);
    }

    fn move_selection(&mut self, delta: isize) {
        let len = self.queue.lock().unwrap().len();
        if len == 0 {
            self.list_state.select(None);
            return;
        }
        let current = self.list_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, (len - 1) as isize) as usize;
        self.list_state.select(Some(next));
    }

    fn remove_selected(&mut self) {
        let Some(idx) = self.list_state.selected() else {
            self.set_status(StatusMessage::error("Queue is empty"));
            return;
        };

        let removed = self.queue.lock().unwrap().remove(idx);
        match removed {
            Some(song) => self.set_status(StatusMessage::info(format!("Removed: {}", song.title))),
            None => self.set_status(StatusMessage::error("Selected track is no longer queued")),
        }
    }

    fn clear_queue(&mut self) {
        let count = self.queue.lock().unwrap().clear();
        self.list_state.select(None);
        if count == 0 {
            self.set_status(StatusMessage::info("Queue is already empty"));
        } else {
            self.set_status(StatusMessage::info(format!("Cleared {count} track(s)")));
        }
    }

    fn execute_command(&mut self, raw: &str) {
        if raw.is_empty() {
            return;
        }

        let (cmd, arg) = match raw.split_once(char::is_whitespace) {
            Some((c, rest)) => (c, rest.trim()),
            None => (raw, ""),
        };

        match cmd {
            "add" => self.enqueue_song(arg),
            "skip" | "next" => self.skip_current(),
            "pause" => self.set_pause_explicit(true),
            "resume" | "play" => self.set_pause_explicit(false),
            "autoplay" => match arg {
                "" | "toggle" => self.toggle_autoplay(),
                "on" | "enable" => self.set_autoplay(true),
                "off" | "disable" => self.set_autoplay(false),
                _ => self.set_status(StatusMessage::error("Usage: autoplay [on|off]")),
            },
            "clear" => self.clear_queue(),
            "help" => self.show_help = true,
            "quit" | "exit" => self.request_quit(),
            "remove" | "rm" => match arg.parse::<usize>() {
                Ok(n) if n >= 1 => {
                    let removed = self.queue.lock().unwrap().remove(n - 1);
                    match removed {
                        Some(song) => {
                            self.set_status(StatusMessage::info(format!(
                                "Removed #{n}: {}",
                                song.title
                            )));
                        }
                        None => self.set_status(StatusMessage::error(format!(
                            "Track #{n} is out of range"
                        ))),
                    }
                }
                _ => self.set_status(StatusMessage::error("Usage: remove <track-number>")),
            },
            _ => self.set_status(StatusMessage::error(format!(
                "Unknown command '{cmd}'. Type 'help' or press [?]."
            ))),
        }
    }

    fn render(&mut self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(4),
                Constraint::Length(3),
                Constraint::Min(6),
                Constraint::Length(3),
                Constraint::Length(1),
            ])
            .split(frame.area());

        let (current_song, is_paused, autoplay, status) = {
            let state = self.playback.lock().unwrap();
            (
                state.current_song.clone(),
                state.is_paused,
                state.autoplay,
                state.status.clone(),
            )
        };
        let queue_items = self.queue.lock().unwrap().items();

        self.render_banner(frame, chunks[0], current_song.is_some(), is_paused, autoplay);
        self.render_now_playing(frame, chunks[1], current_song.as_deref(), is_paused);
        self.render_queue(frame, chunks[2], &queue_items);
        self.render_prompt_and_status(frame, chunks[3], status.as_ref());
        self.render_footer(frame, chunks[4]);

        if self.show_help {
            self.render_help_modal(frame);
        }
    }

    fn render_banner(
        &self,
        frame: &mut Frame,
        area: Rect,
        is_playing: bool,
        is_paused: bool,
        autoplay: bool,
    ) {
        let (badge_label, badge_color) = if !is_playing {
            (" ⏹ IDLE ", Color::DarkGray)
        } else if is_paused {
            (" ⏸ PAUSED ", Color::Yellow)
        } else {
            (" ▶ PLAYING ", Color::Green)
        };

        let (auto_label, auto_color) = if autoplay {
            (" ↻ AUTOPLAY ", Color::Cyan)
        } else {
            (" ↻ AUTO: OFF ", Color::DarkGray)
        };

        let lines = vec![
            Line::from(vec![
                Span::styled(
                    r"  /\___/\  ",
                    Style::default()
                        .fg(Color::Magenta)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "N E K O",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("  — Terminal Audio Player  ", Style::default().fg(Color::Gray)),
                Span::styled(
                    badge_label,
                    Style::default()
                        .fg(Color::Black)
                        .bg(badge_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
                Span::styled(
                    auto_label,
                    Style::default()
                        .fg(Color::Black)
                        .bg(auto_color)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled(" ( =^.^= ) ", Style::default().fg(Color::Magenta)),
                Span::styled(
                    "Stream & queue YouTube audio via yt-dlp + MPV",
                    Style::default().fg(Color::DarkGray),
                ),
            ]),
        ];

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Magenta));
        let banner = Paragraph::new(lines).block(block);
        frame.render_widget(banner, area);
    }

    fn render_now_playing(
        &self,
        frame: &mut Frame,
        area: Rect,
        current_song: Option<&str>,
        is_paused: bool,
    ) {
        let (border_color, line) = match current_song {
            Some(song) if is_paused => (
                Color::Yellow,
                Line::from(vec![
                    Span::styled(
                        " ⏸ ",
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        song,
                        Style::default()
                            .fg(Color::White)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("  (paused)", Style::default().fg(Color::Yellow)),
                ]),
            ),
            Some(song) => (
                Color::Cyan,
                Line::from(vec![
                    Span::styled(
                        " ♪ ",
                        Style::default()
                            .fg(Color::Green)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        song,
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
            ),
            None => (
                Color::DarkGray,
                Line::from(Span::styled(
                    " Nothing playing — press [a] to add a song",
                    Style::default().fg(Color::DarkGray),
                )),
            ),
        };

        let block = Block::default()
            .title(Span::styled(
                " Now Playing ",
                Style::default()
                    .fg(border_color)
                    .add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(border_color));

        let widget = Paragraph::new(line).block(block);
        frame.render_widget(widget, area);
    }

    fn render_queue(&mut self, frame: &mut Frame, area: Rect, queue_items: &[Track]) {
        let title = if queue_items.is_empty() {
            " Queue (empty) ".to_string()
        } else {
            format!(" Queue ({}) ", queue_items.len())
        };

        let block = Block::default()
            .title(Span::styled(
                title,
                Style::default()
                    .fg(Color::Blue)
                    .add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Blue));

        if queue_items.is_empty() {
            let empty_msg = Paragraph::new(Line::from(vec![
                Span::styled("Queue is empty. Press ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    "[a]",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" to add a track or ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    "[:]",
                    Style::default()
                        .fg(Color::Magenta)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" for commands.", Style::default().fg(Color::DarkGray)),
            ]))
            .alignment(Alignment::Center)
            .block(block);
            frame.render_widget(empty_msg, area);
            return;
        }

        let items: Vec<ListItem> = queue_items
            .iter()
            .enumerate()
            .map(|(i, song)| {
                let mut spans = vec![
                    Span::styled(
                        format!("{:>2}. ", i + 1),
                        Style::default().fg(Color::Yellow),
                    ),
                    Span::styled(song.title.as_str(), Style::default().fg(Color::White)),
                ];
                if song.is_autoplay {
                    spans.push(Span::styled(" [auto]", Style::default().fg(Color::Magenta)));
                }
                ListItem::new(Line::from(spans))
            })
            .collect();

        let list = List::new(items)
            .block(block)
            .highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▶ ");

        frame.render_stateful_widget(list, area, &mut self.list_state);
    }

    fn render_prompt_and_status(
        &self,
        frame: &mut Frame,
        area: Rect,
        status: Option<&StatusMessage>,
    ) {
        let (title, border_color, line) = match self.mode {
            InputMode::Adding => (
                " Add Track (Enter: enqueue, Esc: cancel) ",
                Color::Green,
                Line::from(vec![
                    Span::styled(
                        "add> ",
                        Style::default()
                            .fg(Color::Green)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(self.input.as_str(), Style::default().fg(Color::White)),
                    Span::styled("█", Style::default().fg(Color::Green)),
                ]),
            ),
            InputMode::Command => (
                " Command (Enter: run, Esc: cancel) ",
                Color::Magenta,
                Line::from(vec![
                    Span::styled(
                        "neko> ",
                        Style::default()
                            .fg(Color::Magenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(self.input.as_str(), Style::default().fg(Color::White)),
                    Span::styled("█", Style::default().fg(Color::Magenta)),
                ]),
            ),
            InputMode::Normal => match status {
                Some(msg) => {
                    let (badge, color) = match msg.level {
                        StatusLevel::Success => (" OK ", Color::Green),
                        StatusLevel::Info => (" INFO ", Color::Cyan),
                        StatusLevel::Error => (" ERR ", Color::Red),
                    };
                    (
                        " Status ",
                        color,
                        Line::from(vec![
                            Span::styled(
                                badge,
                                Style::default()
                                    .fg(Color::Black)
                                    .bg(color)
                                    .add_modifier(Modifier::BOLD),
                            ),
                            Span::raw(" "),
                            Span::styled(msg.text.as_str(), Style::default().fg(color)),
                        ]),
                    )
                }
                None => (
                    " Status ",
                    Color::DarkGray,
                    Line::from(Span::styled(
                        "Ready — press [a] to add a song, [:] for command prompt, or [?] for help",
                        Style::default().fg(Color::DarkGray),
                    )),
                ),
            },
        };

        let block = Block::default()
            .title(Span::styled(
                title,
                Style::default()
                    .fg(border_color)
                    .add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(border_color));

        let widget = Paragraph::new(line).block(block);
        frame.render_widget(widget, area);
    }

    fn render_footer(&self, frame: &mut Frame, area: Rect) {
        let key_style = Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD);
        let desc_style = Style::default().fg(Color::Gray);

        let line = Line::from(vec![
            Span::styled(" [a]", key_style),
            Span::styled(" Add  ", desc_style),
            Span::styled("[:]", key_style),
            Span::styled(" Cmd  ", desc_style),
            Span::styled("[Space]", key_style),
            Span::styled(" Pause/Resume  ", desc_style),
            Span::styled("[s]", key_style),
            Span::styled(" Skip  ", desc_style),
            Span::styled("[r]", key_style),
            Span::styled(" Autoplay  ", desc_style),
            Span::styled("[↑/↓]", key_style),
            Span::styled(" Select  ", desc_style),
            Span::styled("[d]", key_style),
            Span::styled(" Remove  ", desc_style),
            Span::styled("[c]", key_style),
            Span::styled(" Clear  ", desc_style),
            Span::styled("[?]", key_style),
            Span::styled(" Help  ", desc_style),
            Span::styled("[q]", key_style),
            Span::styled(" Quit", desc_style),
        ]);

        frame.render_widget(Paragraph::new(line), area);
    }

    fn render_help_modal(&self, frame: &mut Frame) {
        let popup_area = centered_rect(68, 70, frame.area());
        frame.render_widget(Clear, popup_area);

        let key_style = Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD);
        let cmd_style = Style::default()
            .fg(Color::Magenta)
            .add_modifier(Modifier::BOLD);
        let section_style = Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD);

        let lines = vec![
            Line::from(Span::styled("Keybindings", section_style)),
            Line::from(vec![
                Span::styled("  a          ", key_style),
                Span::raw("Open add-track prompt"),
            ]),
            Line::from(vec![
                Span::styled("  :          ", key_style),
                Span::raw("Open command prompt (neko>)"),
            ]),
            Line::from(vec![
                Span::styled("  Space      ", key_style),
                Span::raw("Pause / resume current track"),
            ]),
            Line::from(vec![
                Span::styled("  s / n      ", key_style),
                Span::raw("Skip current track"),
            ]),
            Line::from(vec![
                Span::styled("  r          ", key_style),
                Span::raw("Toggle radio autoplay"),
            ]),
            Line::from(vec![
                Span::styled("  ↑/↓ or j/k ", key_style),
                Span::raw("Select track in queue"),
            ]),
            Line::from(vec![
                Span::styled("  d / Del    ", key_style),
                Span::raw("Remove selected track from queue"),
            ]),
            Line::from(vec![
                Span::styled("  c          ", key_style),
                Span::raw("Clear entire queue"),
            ]),
            Line::from(vec![
                Span::styled("  ? / q      ", key_style),
                Span::raw("Toggle help / quit Neko"),
            ]),
            Line::from(""),
            Line::from(Span::styled("Command Prompt (press [:])", section_style)),
            Line::from(vec![
                Span::styled("  add <query>  ", cmd_style),
                Span::raw("Search & queue a track"),
            ]),
            Line::from(vec![
                Span::styled("  pause/resume ", cmd_style),
                Span::raw("Pause or resume playback"),
            ]),
            Line::from(vec![
                Span::styled("  skip / next  ", cmd_style),
                Span::raw("Skip current track"),
            ]),
            Line::from(vec![
                Span::styled("  autoplay     ", cmd_style),
                Span::raw("Toggle autoplay (or: autoplay on|off)"),
            ]),
            Line::from(vec![
                Span::styled("  remove <#>   ", cmd_style),
                Span::raw("Remove track number # from queue"),
            ]),
            Line::from(vec![
                Span::styled("  clear / quit ", cmd_style),
                Span::raw("Clear queue or exit Neko"),
            ]),
        ];

        let block = Block::default()
            .title(Span::styled(
                " Neko Help (Esc or ? to close) ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Cyan));

        let modal = Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false });
        frame.render_widget(modal, popup_area);
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
