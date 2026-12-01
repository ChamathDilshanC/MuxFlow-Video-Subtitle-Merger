<p align="center">
  <img src="assets/iconoir/media-video.svg" width="48" height="48" alt="MuxFlow video icon">
</p>

<h1 align="center">MuxFlow — Video &amp; Subtitle Merger</h1>

MuxFlow is an offline-first Windows desktop application for pairing video and subtitle files and remuxing one MKV output per video.

## Download

Download the latest Windows x64 installer from the [MuxFlow 1.0.0 GitHub Release](https://github.com/ChamathDilshanC/MuxFlow-Video-Subtitle-Merger/releases/download/v1.0.0/MuxFlow_1.0.0_x64-setup.exe). Verify it with the [SHA-256 checksum](https://github.com/ChamathDilshanC/MuxFlow-Video-Subtitle-Merger/releases/download/v1.0.0/MuxFlow_1.0.0_x64-setup.exe.sha256), or download the [complete Windows package](https://github.com/ChamathDilshanC/MuxFlow-Video-Subtitle-Merger/releases/download/v1.0.0/MuxFlow_1.0.0_windows_x64.zip).

> The repository is private, so GitHub sign-in with repository access is required to download these files.

## Product Status

- **Implemented:** Tauri v2 desktop shell, React/TypeScript UI, Rust import/pairing/queue services, NSIS installer, and bundled MKVToolNix runtime.
- **Verified:** Frontend build, frontend tests, Rust formatting, Rust Clippy, release build, executable launch, and NSIS installer generation.
- **Clean VM check:** Pending; installer and engine should be smoke-tested on a Windows machine without MKVToolNix installed.

## Target Platform

- Windows 10/11 x64
- Offline operation
- One MKV output per source video
- Default no re-encoding; use `mkvmerge` for remuxing

## Proposed Technology Stack

- Tauri v2
- React + TypeScript + Vite
- Tailwind CSS + shadcn/ui + Lucide icons
- Zustand
- Rust
- MKVToolNix `mkvmerge`
- Vitest, React Testing Library, Rust tests, and Windows end-to-end smoke tests
- Tauri NSIS installer

## Repository Structure

```text
ARCHITECTURE.md       Root architecture reference
AGENTS.md             Permanent repository engineering instructions
CONTRIBUTING.md       Development and contribution workflow
CONTRIBUTORS.md       Maintainer roster
docs/
  README.md           Documentation index
  ARCHITECTURE.md     System architecture and implementation blueprint
  PRD.md              Product requirements
  DESIGN_SYSTEM.md    UI and interaction standards
```

## Development Status

```powershell
npm install
npm run tauri:dev
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri:build -- --bundles nsis
```

The Windows NSIS artifact is generated at `src-tauri/target/release/bundle/nsis/MuxFlow_1.0.0_x64-setup.exe`.

## Documentation

- [Documentation index](docs/README.md)
- [Product requirements](docs/PRD.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Design system](docs/DESIGN_SYSTEM.md)
- [Contributing](CONTRIBUTING.md)

## License

No license is currently established in this workspace. Do not redistribute MuxFlow or bundled MKVToolNix artifacts until licensing and redistribution requirements are verified.
