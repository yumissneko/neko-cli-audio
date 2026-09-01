# Neko 🎵

**Neko** is a Rust-powered terminal music player that lets you search for and stream audio directly from the command line.

Built as a hands-on Rust systems project, Neko uses multithreading, shared state, process management, and inter-process communication to manage audio playback.

## Features

- 🔎 Search and stream audio from YouTube
- 📋 Queue-based song management
- ▶️ Sequential playback
- ⏭️ Skip songs
- ⏸️ Pause and resume playback
- 🎵 Display currently playing song
- 🧵 Multithreaded playback
- 🔒 Thread-safe shared state using `Arc<Mutex<T>>`
- 🔌 MPV control through Windows Named Pipe IPC

## Architecture

```mermaid
flowchart TD
    A[User / CLI] --> B[Main Thread]
    B --> C[Shared Queue]
    B --> D[Skip Flag]
    B --> E[MPV IPC]

    C --> F[Player Thread]
    F --> G[yt-dlp]
    G --> H[Audio Stream]
    H --> I[MPV]

    F --> J[Current Song State]
    B --> J
```

## How It Works

Neko separates user interaction from audio playback using two threads:

* **Main thread** handles CLI input and queue commands.
* **Player thread** continuously checks the queue and manages playback.

Shared state between the threads is protected using Rust's:

```text
Arc<Mutex<T>>
```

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

* [Rust](https://www.rust-lang.org/)
* [yt-dlp](https://github.com/yt-dlp/yt-dlp)
* [MPV](https://mpv.io/)

> Neko currently targets Windows. Make sure `yt-dlp` and `mpv.exe` are available in your system `PATH`.

## Installation

Clone the repository:

```bash
git clone https://github.com/yumissneko/neko-cli-audio.git
cd neko-cli-audio
```

Install Neko:

```bash
cargo install --path .
```

Make sure `yt-dlp` and `mpv.exe` are available in your system `PATH`.

## Usage

Start Neko:

```bash
neko
```

### Commands

| Command       | Description                          |
| ------------- | ------------------------------------ |
| `add <query>` | Add a song/search query to the queue |
| `list`        | Display the current queue            |
| `skip`        | Skip the currently playing song      |
| `pause`       | Pause playback                       |
| `resume`      | Resume playback                      |
| `quit`        | Exit Neko                            |

### Example

```text
neko> add "Carti - Magnolia"
neko> add "Travis Scott - FE!N"
neko> list

1. Carti - Magnolia
2. Travis Scott - FE!N

neko [Playing : Carti - Magnolia]> pause
Paused

neko [Playing : Carti - Magnolia]> resume
Resumed

neko [Playing : Carti - Magnolia]> skip
neko [Playing : Travis Scott - FE!N]>
```

## Technical Highlights

### Multithreading

The CLI remains responsive while audio playback runs in a separate thread.

### Shared State

The queue, skip state, and current playback state are shared safely between threads using:

```rust
Arc<Mutex<T>>
```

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
├── main.rs       # CLI, commands, shared state and player thread
├── player.rs     # yt-dlp + MPV playback
└── queue.rs      # Queue implementation
```