# Neko 🎵

**Neko** is a Rust-powered terminal music player that lets you search for and stream audio directly from the command line.

Built as a hands-on Rust systems project, Neko uses multithreading, shared state, process management, and inter-process communication to manage audio playback.

## Features

- 🖥️ Full-screen terminal interface
- 🔎 Search and stream audio from YouTube
- 📋 Queue-based song management
- ▶️ Sequential playback
- ⏭️ Skip songs
- ⏸️ Pause and resume playback
- 🗑️ Remove songs or clear the queue
- 🎵 Display currently playing song
- 🧵 Multithreaded playback
- 🔒 Thread-safe shared state using `Arc<Mutex<T>>`
- 🔌 MPV control through Windows Named Pipe IPC

## Architecture

```mermaid
flowchart TD
    A[User] --> B[Main Thread / TUI]
    B --> C[Shared Queue]
    B --> D[Shared Playback State]
    B --> E[MPV IPC]

    C --> F[Player Thread]
    D <--> F
    F --> G[yt-dlp]
    G --> H[Audio Stream]
    H --> I[MPV]
    E --> I
```

## How It Works

Neko separates user interaction from audio playback using two threads:

* **Main thread** draws the terminal interface and handles keyboard input.
* **Player thread** continuously checks the queue and manages playback.

Shared state between the threads is protected using Rust's `Arc<Mutex<T>>`.

The audio pipeline is:

```text
YouTube
   ↓
yt-dlp
   ↓
Audio Stream
   ↓
MPV
```

`yt-dlp` extracts the audio stream and pipes it directly into MPV, which handles playback.

Pause and resume commands are sent directly to MPV using **JSON IPC over a Windows Named Pipe**.

## Requirements

Neko currently targets Windows. You need [Rust](https://www.rust-lang.org/), [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [MPV](https://mpv.io/).

### 1. Install yt-dlp and MPV

Open PowerShell and run:

```powershell
winget install yt-dlp.yt-dlp
winget install shinchiro.mpv
```

### 2. Add MPV to your PATH

The MPV package may not add itself to PATH. If it was installed in `C:\Program Files\MPV Player`, run this once:

```powershell
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
[Environment]::SetEnvironmentVariable("Path", "$userPath;C:\Program Files\MPV Player", "User")
```

### 3. Check the installation

Close and reopen your terminal, then run:

```powershell
yt-dlp --version
mpv --version
```

Both should print a version number.

## Installation

```bash
git clone https://github.com/yumissneko/neko-cli-audio.git
cd neko-cli-audio
cargo install --path .
```

## Usage

Start Neko:

```bash
neko
```

To see the help text without opening the interface:

```bash
neko help
```

### Keybindings

| Key               | Action                      |
| ----------------- | --------------------------- |
| `a`               | Add a song to the queue     |
| `:`               | Open the command prompt     |
| `Space`           | Pause or resume             |
| `s` / `n`         | Skip the current song       |
| `↑` `↓` / `k` `j` | Move through the queue      |
| `d` / `Del`       | Remove the selected song    |
| `c`               | Clear the queue             |
| `?`               | Show or hide help           |
| `q` / `Ctrl+C`    | Quit Neko                   |

### Commands

Press `:` and type a command:

| Command            | Description                  |
| ------------------ | ---------------------------- |
| `add <query>`      | Add a song to the queue      |
| `pause`            | Pause playback               |
| `resume` / `play`  | Resume playback              |
| `skip` / `next`    | Skip the current song        |
| `remove <#>` / `rm <#>` | Remove a song by its number |
| `clear`            | Clear the queue              |
| `help`             | Show help                    |
| `quit` / `exit`    | Exit Neko                    |

## Troubleshooting

If songs stop playing, update yt-dlp first:

```powershell
winget upgrade yt-dlp.yt-dlp
```

## Technical Highlights

### Multithreading

The interface remains responsive while audio playback runs in a separate thread.

### Shared State

The queue and playback state (current song, pause, skip, quit and status messages) are shared safely between threads using `Arc<Mutex<T>>`.

### Process Management

Neko manages external processes for:

* `yt-dlp` — audio extraction
* `mpv` — audio playback

Audio is streamed between processes using standard OS pipes.

### Inter-Process Communication

MPV exposes a Windows Named Pipe that Neko uses to send JSON commands for playback control.

```text
Neko
  │
  │ JSON IPC
  ▼
MPV
```

## Project Structure

```text
src/
├── main.rs       # Entry point, shared state and player thread
├── ui.rs         # Terminal interface, keybindings and commands
├── player.rs     # yt-dlp + MPV playback
└── queue.rs      # Queue implementation
```
