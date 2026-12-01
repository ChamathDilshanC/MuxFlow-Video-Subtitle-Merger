# MuxFlow Product Requirements Document

## Executive Summary

MuxFlow is an offline Windows desktop application that matches multiple video files with subtitle files and creates one MKV per video through lossless remuxing.

## Evidence Status

The requirements below describe the V1 product target. The desktop shell, import UI, pairing engine, queue services, and NSIS build exist in this repository. Real clean-machine media smoke testing remains open.

## Target Users

- Users organizing series or video collections
- Users who need to embed subtitles without re-encoding
- Users who prefer a visual, batch-oriented desktop workflow

## Goals

- Import multiple videos and subtitles in one operation.
- Match episode-aware filenames conservatively.
- Require confirmation for ambiguous mappings.
- Remux supported video and subtitle tracks into MKV outputs.
- Provide accurate per-job and overall progress.
- Preserve source files and avoid accidental overwrite.

## Non-Goals

- Subtitle downloading or translation
- Permanent subtitle burning
- Cloud hosting or accounts
- Video transcoding by default
- MP4 subtitle export
- DRM circumvention
- In-place editing

## MVP Functional Requirements

| ID | Requirement | Acceptance Criteria |
|---|---|---|
| FR-001 | Import multiple video files | The app accepts supported video files through a native multi-file picker or drag and drop. |
| FR-002 | Import subtitle files | The app accepts SRT, ASS, SSA, and VTT subtitles. |
| FR-003 | Folder import | Folder import scans only the selected folder unless recursive scanning is explicitly enabled. |
| FR-004 | Duplicate prevention | Normalized duplicate paths create only one library entry. |
| FR-005 | Episode parsing | S01E09, S1E9, 1x09, Season/Episode, Ep09, and zero-padded variants are parsed. Quality, source, year, and release tags are not episodes. |
| FR-006 | Conservative auto-pairing | Normalize release tags and episode labels before comparing series names. A unique episode match can pair a seasonless subtitle when the imported videos contain no competing season; ambiguous or conflicting series matches require review. |
| FR-007 | Manual pairing | Users can explicitly change, add, remove, or confirm a pairing. |
| FR-008 | Position fallback | Position-based pairing is disabled by default and requires explicit confirmation. |
| FR-009 | Queue processing | One merge job is active at a time. |
| FR-010 | Progress reporting | Per-job and overall progress reflect the actual merge operation. |
| FR-011 | Cancel control | The active job can be cancelled and remaining jobs can be stopped after the active job. |
| FR-012 | Retry | Failed jobs are actually reprocessed without rerunning successful jobs; the previous failure detail remains visible during the retry and clears after success. |
| FR-013 | Safe output | Outputs are written to a user-selected folder and source files are never modified or deleted. |
| FR-014 | Output verification | Completed output is finalized only after track verification succeeds. |
| FR-015 | Subtitle defaults | A selected default subtitle language or track can be represented in the MKV. |
| FR-016 | Native distribution | A Windows NSIS setup installs the app and a tested `mkvmerge` engine bundle. |

## Primary User Workflows

1. Import videos.
2. Import subtitles.
3. Review automated pairings and conflicts.
4. Resolve unmatched or ambiguous pairs.
5. Select output folder and options.
6. Merge ready jobs.
7. Review completion or failure status.
8. Open the output folder or retry failures.

## Edge Cases

- Duplicate source paths
- Missing subtitles
- Multiple subtitles for one episode
- One subtitle reused across episodes
- Mixed series in the same import
- Unsupported file formats
- Corrupt or unreadable media
- Insufficient output disk space
- Existing output filename
- Cancellation during active processing
- MKVToolNix missing or incompatible

## Non-Functional Requirements

- Responsive operation for lists larger than 100 items
- Natural episode sorting
- Keyboard and screen-reader accessibility
- Clear textual status and contrast
- Atomic settings writes
- No network operations or accounts required
- No broad frontend shell-command permissions
- MKVToolNix runs without opening a console window
- No sensitive data collection

## Security and Privacy

- Source and subtitle files remain local.
- File paths and settings are the only persistent user data for V1.
- The Rust process layer validates merge arguments.
- Secrets are not required for the core application.

## Dependencies

- MKVToolNix `mkvmerge`
- Tauri runtime and plugins
- React and TypeScript runtime dependencies
- Rust standard and third-party dependencies

## Risks

- Bundled `mkvmerge` may require runtime DLLs and redistribution materials.
- Filename-only matching cannot prove subtitle synchronization.
- MP4 subtitle track support differs from Matroska.
- Large files may expose storage and disk-space failures.
- Ambiguous series names can cause false matching.

## Roadmap

### V1

- Batch import and matching
- Manual pair review
- One subtitle track per video minimum
- Single-worker queue
- Safe MKV remuxing
- Cancel, stop after current, and retry
- NSIS setup and uninstall

### V1.1

- Multiple subtitle tracks per episode
- Timing offset
- Drag ordering
- Themes
- History
- Subtitle preview
- Desktop notifications

## Success Indicators

- A unique episode pair is detected without a manual override.
- Ambiguous and missing matches never receive false success labels.
- Completed MKV files retain source video/audio quality and expose selected subtitle tracks.
- The application can be installed and used on a clean Windows VM.
