# obs-chat-merge-rs

Versi Rust dari `obs-chat-merge`. Chat TikTok + YouTube → satu overlay OBS.

Alasan ada: ringan. Binary release **12 MB**, RSS saat idle **~6 MB**. Versi Node: node_modules 32 MB, RSS **~95 MB**.

## Build

Pakai Rust stable (dibangun dengan 1.100). Di Windows, build langsung di PC karena target default `x86_64-pc-windows-msvc`. Dari Linux butuh toolchain MSVC untuk hasil `.exe`.

## Jalankan

Taruh `obs-chat-merge-rs.exe`, `config.json`, dan folder `public/` dalam satu folder. Jalankan exe dari folder itu.

Isi `config.json`:

```json
"tiktok": { "username": "username_tiktok" },
"youtube": { "channelId": "UCxxxx", "handle": "" }
```

`handle` boleh dipakai (tanpa `@`), `channelId` alternatif. Kosongkan salah satu.

OBS → Sources → **+** → **Browser** → `http://127.0.0.1:6975/`.

## Custom

- `config.display`: `fontSize`, `fontFamily`, `align`, `theme`, `showAvatar`, `showPlatform`, `max`, `ttl`.
- CSS: edit `public/overlay.html` — dibaca saat runtime, tanpa rebuild. Kalau file hilang, CSS fallback ikut ter-embed di binary.

## Uji

```bash
cargo test
```

Tanpa live: `/demo` atau `/demo?platform=youtube`.

## Status verifikasi

- `cargo test`: 2/2 PASS.
- Build release sukses, binary jalan, SSE + render overlay terverifikasi di browser.
- **Belum diuji terhadap live chat sungguhan** — butuh username TikTok / channel YouTube kamu.
- Library unofficial (`piratetok-live-rs`, `youtube_chat` 0.2.2) bisa putus kalau protokol berubah.
- Gift/superchat/TTS belum ada.
