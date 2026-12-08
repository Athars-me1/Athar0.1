# ClipForge Studio Release Checklist

## Source
- [ ] `pnpm install --frozen-lockfile`
- [ ] `pnpm check`
- [ ] `pnpm format:check`
- [ ] `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml --release`

## Artifacts
- [ ] yt-dlp, ffmpeg, ffprobe and separator-worker versions pinned in `resources/tools/manifest.json`
- [ ] every tool has size and SHA-256
- [ ] every shipped model has SHA-256 in `resources/models/manifest.json`
- [ ] `workers/separator/requirements.lock` has hashes
- [ ] `pnpm release:verify` passes

## Rights and safety
- [ ] URL workflows require rights confirmation
- [ ] DRM, login, private, paid, members-only content is blocked with the standard message
- [ ] no cookie import, browser-profile reading, proxy or geo-bypass code
- [ ] playlists and channels are refused

## Clean-machine test (Windows 10 and 11, no Python, no global ffmpeg/yt-dlp)
- [ ] per-machine install prompts for elevation
- [ ] WebView2 bootstrap works
- [ ] onboarding appears once
- [ ] Repair Center shows every bundled tool OK
- [ ] inspect local MP4 → extract WAV → trim → split (safe) → Creator Pack
- [ ] inspect public URL → confirm rights → download → cancel a second download → retry
- [ ] diagnostic ZIP exports
- [ ] restart keeps jobs and assets
- [ ] uninstall leaves user outputs untouched

## 8GB laptop
- [ ] idle shell under 250MB
- [ ] one separation job, one FFmpeg-heavy job at a time
- [ ] safe separation refuses below 3GB free RAM
- [ ] cancel completes within 5 seconds
- [ ] failed temp expires after 48h, logs rotate after 30 days

## Signing
- [ ] exe and NSIS installer Authenticode signed with timestamp
- [ ] `SHA256SUMS.txt` generated after signing
