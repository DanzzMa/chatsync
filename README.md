# ChatSync

Chat merger TikTok + YouTube untuk OBS overlay — ringan, cepat, transparan.

## Kenapa Ada

Streamer butuh baca chat dari banyak platform sekaligus. ChatSync gabungin TikTok + YouTube jadi satu overlay OBS dengan footprint minimal.

**Rust binary 12 MB, RSS ~6 MB** (vs Node.js: 32 MB `node_modules` + 95 MB RSS)

## Fitur

- **Multi-platform**: TikTok live + YouTube live (channel ID atau @handle)
- **OBS overlay**: Browser Source HTML/CSS transparan, fade-in animation, platform badge, avatar
- **Web settings**: edit config lewat `/settings`, tanpa manual edit JSON
- **SSE real-time**: Server-Sent Events, history 40 pesan, auto-reconnect
- **Demo endpoint**: `/demo` untuk test overlay tanpa live sungguhan
- **Ringan**: single binary, low memory, production-ready

## Install

### Windows

1. Download `chatsync.exe` dari [Releases](https://github.com/DanzzMa/chatsync/releases)
2. Siapkan `config.json` (copy dari `config.example.json`):

```json
{
  "port": 6975,
  "tiktok": { "username": "@yourhandle" },
  "youtube": { "channelId": "UCxxxxxx", "handle": "@yourchannel" },
  "display": {
    "max": 40,
    "ttl": 20,
    "fontSize": 28,
    "fontFamily": "sans-serif",
    "align": "left",
    "theme": "dark",
    "showAvatar": true,
    "showPlatform": true
  }
}
```

3. Taruh `chatsync.exe`, `config.json`, dan folder `public/` dalam satu folder
4. Jalankan `chatsync.exe`

### Linux / Build Sendiri

```bash
# Clone repo
git clone https://github.com/DanzzMa/chatsync.git
cd chatsync

# Build (butuh Rust stable 1.100+)
cargo build --release

# Jalankan
./target/release/chatsync
```

**Windows build di Linux**: butuh MSVC target (`x86_64-pc-windows-msvc`) atau pakai cross-compile.

## Pakai

### 1. Settings

Buka `http://127.0.0.1:6975/settings` di browser → edit config → Simpan.

Restart server setelah ubah port atau tambah/hapus platform.

### 2. OBS Overlay

1. OBS → Sources → tambah **Browser**
2. URL: `http://127.0.0.1:6975/`
3. Width: 800, Height: 1080 (sesuaikan layout)
4. Custom CSS (opsional): edit `public/overlay.html`

### 3. Custom Config

Override port lewat env:

```bash
PORT=8080 ./chatsync
```

Edit `display` di config atau `/settings`:
- `max`: max chat history
- `ttl`: chat hilang setelah N detik
- `fontSize`, `fontFamily`, `align`: styling
- `theme`: `dark` atau `light`
- `showAvatar`, `showPlatform`: toggle badge

## Test

```bash
# Compile + test
cargo test

# Demo overlay (buka di browser)
http://127.0.0.1:6975/demo
```

## Notes

- **Library unofficial**: `piratetok-live-rs` (TikTok) + `youtube_chat` (YouTube) — rawan putus kalau API berubah
- **Belum diuji live chat sungguhan**: endpoint demo verified, tapi production stream belum
- TikTok: harus live dulu baru connect
- YouTube: bisa pakai channel ID, @handle, atau live video URL

## Tech Stack

- **Backend**: Rust + Axum + Tokio
- **Chat sources**: `piratetok-live-rs`, `youtube_chat`
- **Protocol**: SSE (Server-Sent Events)
- **Frontend**: Vanilla JS, zero deps

## License

MIT
