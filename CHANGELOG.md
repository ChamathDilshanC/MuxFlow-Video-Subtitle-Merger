# Changelog

## Unreleased

- Added the official Windows x64 whisper.cpp CPU runtime to the AI resource payload.
- Added a standalone PyInstaller-built CTranslate2/SentencePiece translator helper with Korean→Sinhala support through local NLLB model imports.
- Added HTTPS model downloads with byte-count and SHA-256 verification for official Whisper Small and Base files.
- Verified a real Korean clip through transcription, translation, UTF-8 SRT output, cancellation, and MKV soft-track muxing.
- Open release issue: the optimized Windows executable currently reports `0xc00000fd` on startup on the validation host.
