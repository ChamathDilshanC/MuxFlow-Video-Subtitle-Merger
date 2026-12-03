# MuxFlow Offline AI System

## Status and scope

This document describes the implemented AI Subtitle Studio boundary and the remaining release gates.

- **Implemented:** Rust-owned capability discovery, media probing, audio-track selection, FFmpeg extraction arguments, bundled whisper.cpp process invocation, SRT/VTT parsing and validation, atomic subtitle export, bundled standalone translator-helper invocation, batch job events, cancellation, checksum-verified Whisper model download/import, model-directory import, subtitle review editing, and verified mkvmerge soft-track muxing.
- **Verified:** A real Korean clip was transcribed with the official whisper.cpp Windows x64 CPU runtime and translated to Sinhala with the packaged `muxflow-translator.exe`; IDs, ordering, timestamps, UTF-8 output, cancellation, and a resulting MKV subtitle track were checked. Rust unit tests and TypeScript build/tests also pass.
- **Release blocker:** The optimized unpackaged release executable currently exits on this Windows host with `0xc00000fd` (stack overflow) before showing a window. The debug build opens and the standalone AI pipeline succeeds, but the NSIS installer must not be called clean-machine verified until this startup regression is resolved.
- **Open Question:** A redistribution-compliant commercial translation model and a clean-machine installer test are still required before calling NLLB-backed translation part of a public commercial release.

## Local pipeline

For each selected video, one worker performs the following sequence:

1. `ffprobe` reads the duration and audio stream metadata.
2. `ffmpeg` extracts the selected track as 16-bit, 16 kHz, mono PCM WAV in an isolated app-cache job directory.
3. `whisper-cli` from whisper.cpp reads the WAV with a multilingual ggml model and writes timestamped SRT/JSON output. MuxFlow does not use Whisper's English translation mode; source transcription and translation remain separate.
4. For a different target language, MuxFlow invokes the installed translator helper with a JSON contract containing source segment IDs/text and the source/target language codes. Returned text must have the same segment count; source timestamps are retained and never inferred from translated text length.
5. MuxFlow validates monotonic non-overlapping segments and writes UTF-8 SRT or WebVTT output atomically.
6. If requested, mkvmerge appends the generated subtitle files as selectable soft tracks and verifies that the resulting MKV contains a video track.

The worker is sequential by default, and the CPU thread control is bounded to the discovered recommendation. No network request is made by the generation worker. Model import is a user-triggered local file/directory copy into the application data model directory.

## Runtime locations and contracts

The capability scanner checks, in order, the packaged resource directory (`ai/bin`), `%APPDATA%`-relative app tools, the executable directory, and PATH:

- `ffmpeg(.exe)` and `ffprobe(.exe)`
- `whisper-cli(.exe)` or `main(.exe)`
- `muxflow-translator(.exe)` or `ct2-translator(.exe)`

Whisper models are discovered under the app data directory at `models/whisper/ggml-small.bin` and `models/whisper/ggml-base.bin`. The optional translation directory is `models/translation/nllb-200-distilled-600M`. The helper contract is:

```text
muxflow-translator --input-json <input> --output-json <output>
```

The input JSON includes `modelPath`, `sourceLanguage`, `targetLanguage`, and `segments: [{id,text}]`. The output JSON must include `segments: [{id,text}]` in the same order and count. `tools/muxflow-translator/main.py` implements this contract with CTranslate2 and the local Transformers tokenizer; PyInstaller produces the packaged helper, so end users do not need Python, Rust, Node.js, or a command-line AI installation.

The current supported language catalog is deliberately small and truthful in the UI: English, Korean, Sinhala, Tamil, Hindi, and Japanese. Whisper language codes and NLLB FLORES codes are kept separately because they are not interchangeable.

## Model and license policy

The default ASR preset is multilingual Whisper Small; multilingual Base is also supported. The UI can download either official `ggerganov/whisper.cpp` model through HTTPS and verifies the expected byte count and SHA-256 before atomic installation. Local imports accept only the verified Small/Base files. The model manager displays installed state, disk size, origin, and license message; translation model installation remains explicit local import.

NLLB-200 distilled 600M is not bundled. Its upstream model card identifies `CC-BY-NC-4.0`, 196 FLORES languages, research use, and limitations including long-input quality degradation. It is suitable only as an explicitly imported personal/non-commercial option after the user reviews the terms. A future release needs a separately reviewed translation model before commercial redistribution.

Whisper.cpp CLI flags used by the adapter are `-m`, `-f`, `-l`, `-osrt`, `-oj`, `-of`, `-t`, and `-np`, matching the upstream CLI source. The official `whisper-bin-x64.zip` CPU runtime is staged under `src-tauri/resources/ai/bin` and carries its MIT notice. FFmpeg/ffprobe remain discovered from the local Windows installation or PATH; MKVToolNix notices remain included in the release payload.

## User-visible limitations

- The current branch contains an AI-enabled NSIS build, but its startup regression and the absence of a clean Windows machine mean that installer verification is still pending.
- NLLB conversion and inference were performed locally for personal/research validation only. The converted model is not in the repository or installer and must not be redistributed commercially under its current `CC-BY-NC-4.0` terms.
- The review editor currently supports text correction and export. Timing split/merge, undo/redo, and playback synchronization remain proposed follow-up work.
- Auto-detected language depends on the JSON shape produced by the installed whisper.cpp build; if it is unavailable, MuxFlow records `und` rather than guessing.
- On this Ryzen 5 5500U/16 GB Windows host, 30 seconds of Korean audio took 8.05 seconds wall time / 44.48 CPU seconds with Whisper Small, with a measured peak working set of about 768.5 MB. The packaged translator took 9.98 seconds for five segments in the helper-process test. These are measurements for the test clip, not a long-form throughput guarantee.
