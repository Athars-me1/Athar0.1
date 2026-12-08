# ClipForge Studio

Local-first Windows 10/11 creator utility for **public, non-DRM** media.

- Download public YouTube, Instagram and Facebook posts (rights-gated)
- Extract audio (WAV / MP3 / M4A)
- Split vocals and instrumental on CPU (ONNX, CPU-Safe defaults for 8GB laptops)
- Trim segments
- Export a Creator Pack (`original_video.*`, `audio.wav`, `vocals.wav`, `instrumental.wav`, `metadata.json`, `notes.txt`)
- Library, Queue, Tools, Repair Center, Settings

## Hard limits

ClipForge does not bypass DRM, login, cookies, private, paid, rented, subscription-only or
members-only access. No proxy or geo-bypass. No playlist or channel harvesting. Every URL
workflow requires a rights confirmation that is stored with a timestamp and policy version.

## Stack

Tauri 2 (Rust) · SvelteKit (Svelte 5, adapter-static) · TypeScript · Tailwind 3.4 ·
SQLite (rusqlite, WAL) · sidecars: `yt-dlp`, `ffmpeg`, `ffprobe`, `separator-worker`.

## Quick start (development)

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\bootstrap.ps1
pnpm dev
```

In development, ClipForge resolves tools in this order:
`CLIPFORGE_*` environment variable → `%LOCALAPPDATA%\clipforge\ClipForge Studio\tools\` →
folder next to the executable → `PATH`. Use **Repair Center → Install file** to drop in
reviewed binaries without touching the repository.

## Release

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\package-separator-worker.ps1
powershell -ExecutionPolicy Bypass -File .\scripts\create-tool-manifest.ps1 -ToolDirectory C:\ClipForge\ReviewedTools -YtDlpVersion X -FfmpegVersion Y -SeparatorVersion Z
powershell -ExecutionPolicy Bypass -File .\scripts\install-vocal-model.ps1 -Profile safe -ModelFile C:\path\model.onnx
pnpm release:verify
powershell -ExecutionPolicy Bypass -File .\scripts\build-release.ps1 -ToolDirectory C:\ClipForge\ReviewedTools -SkipSigning
```

See `RELEASE-CHECKLIST.md` for the clean-machine acceptance pass.
