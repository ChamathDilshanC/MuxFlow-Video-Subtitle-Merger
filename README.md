# MuxFlow - Video & Subtitle Merger

MuxFlow is a proposed offline-first Windows desktop application for pairing video and subtitle files and remuxing one MKV output per video. The initial implementation is not yet present in this workspace.

## Product Status

- **Implemented:** Product architecture documentation only.
- **Proposed:** Tauri v2 desktop shell, React/TypeScript UI, Rust backend, and MKVToolNix `mkvmerge`.
- **Not yet present:** Application source, package manifest, tests, installer configuration, and CI workflows.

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

No build, development, test, or packaging commands are available until the application source and package manifests are created. Commands must be documented only after verification against those manifests.

## Documentation

- [Documentation index](docs/README.md)
- [Product requirements](docs/PRD.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Design system](docs/DESIGN_SYSTEM.md)
- [Contributing](CONTRIBUTING.md)

## License

No license is currently established in this workspace. Do not redistribute MuxFlow or bundled MKVToolNix artifacts until licensing and redistribution requirements are verified.
