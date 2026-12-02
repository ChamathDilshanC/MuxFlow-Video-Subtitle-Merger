# MuxFlow Offline AI System

## Status and scope

This document describes the implemented AI Subtitle Studio boundary and the remaining release gates.

- **Implemented:** Rust-owned capability discovery, media probing, audio-track selection, FFmpeg extraction arguments, whisper.cpp process invocation, SRT/VTT parsing and validation, atomic subtitle export, optional translator-helper invocation, batch job events, cancellation, model-directory import, subtitle review editing, and verified mkvmerge soft-track muxing.
- **Verified:** Rust unit tests cover subtitle parsing/export and invalid overlaps; TypeScript build/tests pass.
- **Not bundled in this repository snapshot:** FFmpeg/ffprobe, whisper.cpp, Whisper ggml model files, the translator helper, and translation model files. The UI reports these components as unavailable until installed or staged.
- **Open Question:** A redistribution-compliant commercial translation model and a clean-machine installer test are still required before calling AI generation part of a public release installer.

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

The input JSON includes `modelPath`, `sourceLanguage`, `targetLanguage`, and `segments: [{id,text}]`. The output JSON must include `segments: [{id,text}]` in the same order and count. A production helper must own its CTranslate2/SentencePiece runtime and must not require a system Python installation.

The current supported language catalog is deliberately small and truthful in the UI: English, Korean, Sinhala, Tamil, Hindi, and Japanese. Whisper language codes and NLLB FLORES codes are kept separately because they are not interchangeable.

## Model and license policy

The default ASR preset is multilingual Whisper Small; multilingual Base is available when imported. The model manager displays installed state, disk size, an approximate memory note, origin, and license message. It does not download models automatically and does not treat a missing model as ready.

NLLB-200 distilled 600M is not bundled. Its upstream model card identifies `CC-BY-NC-4.0`, 196 FLORES languages, research use, and limitations including long-input quality degradation. It is suitable only as an explicitly imported personal/non-commercial option after the user reviews the terms. A future release needs a separately reviewed translation model before commercial redistribution.

Whisper.cpp CLI flags used by the adapter are `-m`, `-f`, `-l`, `-osrt`, `-oj`, `-of`, `-t`, and `-np`, matching the upstream CLI source. FFmpeg and MKVToolNix notices must be included in any release payload.

## User-visible limitations

- No AI installer artifact is claimed from this branch. The existing v1.0.2 merge-only installer has not been retrofitted with unverified AI payloads.
- There is no automatic model download or checksum catalog yet; verified model import is the safe current path for air-gapped machines.
- The review editor currently supports text correction and export. Timing split/merge, undo/redo, and playback synchronization remain proposed follow-up work.
- Auto-detected language depends on the JSON shape produced by the installed whisper.cpp build; if it is unavailable, MuxFlow records `und` rather than guessing.
- Performance and Korean→Sinhala quality metrics are unmeasured until legally usable media, model files, and a real Windows CPU pipeline are available.
