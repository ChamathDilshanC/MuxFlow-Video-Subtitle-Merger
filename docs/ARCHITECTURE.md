# MuxFlow — Video & Subtitle Merger

> **Product architecture and implementation specification**
> Version: 1.0 (implementation blueprint)
> Updated: 2026-12-02
> Target: Windows 10/11, x64; release artifact: **MuxFlow_x.y.z_x64-setup.exe**
> Delivery status: **Initial Tauri/React/Rust implementation and Windows NSIS installer are present; clean-machine and end-to-end media validation remain pending.**

---

## 1. Product vision

**MuxFlow** is an offline-first, polished Windows desktop application that pairs multiple videos with their matching subtitles and creates **one MKV output per video**, with the chosen subtitle track(s) embedded as selectable subtitle streams. Example: `Backstreet.Rookie.S01E09.mkv` + `Backstreet.Rookie.S01E09.vtt` → `Backstreet.Rookie.S01E09.mkv` in a distinct output folder.

**The key user experience is:** import 8, 16, or 100 video files and subtitle files at once; see **Videos → Auto Pair → Subtitles** clearly laid out; review the pairs; press **Merge All**; watch per-file and overall progress; open the completed folder. No command line should be required for the installed application.

### Product principles

1. **No re-encoding by default:** use `mkvmerge` to remux source video/audio, preserving their quality, avoiding CPU-intensive rendering. Runtime is primarily driven by disk read/write speed and source file sizes.
2. **No accidental mismatches:** episode-aware matching first; never silently pair ambiguous files merely because list positions happen to align.
3. **Safe by default:** source files never modified, deleted, or overwritten; create outputs in a dedicated user-selected folder.
4. **Fast to operate:** multi-select, folder imports, drag-and-drop, bulk actions, natural sorting, keyboard shortcuts.
5. **Works offline:** no accounts, cloud uploads, tracking, web API, or server backend.
6. **Distributable:** Windows setup `.exe` installs the application and everything it needs, including a properly packaged and tested merge engine.
7. **Honest status:** show clear warnings, meaningful failure explanations, nonfake progress, and recovery actions.

### Explicit scope

**V1 (must ship):** MKV/MP4 source video (plus other formats verified against the bundled engine), VTT/SRT/ASS/SSA subtitles, multi-file and folder import, auto sorting, series/episode pairing, manual mapping, default subtitle language, batch queue, live progress, pause *between jobs*, cancel active job, retry, output safety, Windows NSIS setup `.exe`, a clean uninstall.

**V1.1 (optional):** multiple language tracks per episode, drag-to-reorder, presets, subtitle timing offset, optional subtitle preview, dark/light themes, full history, notifications.

**Not included in V1:** downloading videos or subtitles from third-party services, streaming, subtitle translation, burning text permanently into video pixels, cloud hosting, DRM circumvention, in-place editing, or MP4 subtitle conversion. Outputs are `.mkv` files. MP4 containers have different subtitle codec constraints; treat MP4 export as a separate future feature.

---

## 2. Technology decisions

| Layer | Decision | Reason |
|---|---|---|
| Desktop shell | **Tauri v2** | Native Windows app packaging, small desktop shell, IPC between UI and Rust |
| Frontend | **React + TypeScript + Vite** | Familiar component architecture, predictable state |
| Styling | **Tailwind CSS + shadcn/ui + Lucide icons** | Professional, accessible controls, consistent look |
| Client state | **Zustand** | File lists, pair draft, queue state and UI filters |
| Drag ordering | **@dnd-kit** (if manual reorder implemented) | Accessible keyboard and pointer sorting |
| Long lists | **@tanstack/react-virtual** (when >100 rows) | Avoid rendering hundreds of list items at once |
| Native backend | **Rust / Tauri commands** | File validation, matching, process control, event streaming |
| Media engine | **MKVToolNix `mkvmerge`** | Direct Matroska muxing of video/audio/subtitle tracks |
| File dialogs | **`@tauri-apps/plugin-dialog`** | Multi-select, folder picker, native OS controls |
| Shell/process | **Rust-managed sidecar/process** | Keep execution and argument validation out of untrusted UI |
| Settings persistence | **App-local JSON settings**, atomic writes | No DB required for the initial product |
| Testing | **Vitest + React Testing Library + Rust unit tests + Windows end-to-end smoke tests** | File pairing and packaging must be dependable |
| Installer | **Tauri NSIS** | User-facing Windows `.exe` setup |

**No Python/FastAPI/server/database is required.** The React UI communicates directly with the Rust host using Tauri commands and receives event updates. For V1, prefer Rust ownership of all process launches. The frontend should **not** obtain broad permission to launch arbitrary shell commands.

**Packaging note:** Bundling the `mkvmerge.exe` binary may require its runtime DLLs and license notices. Inventory dependencies; include the full set needed in the installer; test on a clean Windows VM. `externalBin` alone is not proof the tool will work standalone. Respect MKVToolNix's redistribution and source/license requirements before distributing builds. For development, a user-installed MKVToolNix binary can be used as a fallback.

---

## 3. High-level architecture

```mermaid
flowchart TD
    U[User on Windows] --> UI[React / TypeScript UI]
    UI -->|Tauri invoke| API[Rust command layer]
    API --> IMPORT[Import & validation service]
    IMPORT --> PAIR[Filename parser + pair matcher]
    PAIR --> UI
    UI -->|Start/Cancel/Retry| QUEUE[Single-worker merge queue]
    QUEUE --> ENGINE[MKVToolNix mkvmerge process]
    ENGINE -->|progress / warnings| QUEUE
    QUEUE -->|Tauri events| UI
    ENGINE --> OUTPUT[Safe temporary MKV output]
    OUTPUT --> VERIFY[Verify tracks + finalize rename]
    VERIFY --> DONE[Completed MKV output folder]
    SETTINGS[Local application settings] <--> API
```

### Why a single worker by default?

Large files stress disks. One active mux job avoids heavy concurrent reads/writes, unstable timing, and low-storage surprises. Later add user-controlled parallelism (1–2) only after benchmarks. Queue progress and overall progress must be accurate whether source files are hundreds of MB or several GB.

---

## 4. UI/UX specification

### 4.1 Visual language

**Design direction:** polished, restrained dark desktop utility; inspired by professional editing software, **not** a video streaming site. Avoid a cluttered settings-heavy screen and excessive glass effects.

- Background: deep charcoal `#0D1016`; panels `#151A22`; elevated surfaces `#1B2330`.
- Text: near-white `#F3F5F9` and secondary `#9AA4B3`.
- Positive/action accent: fresh mint `#4DE1B0`; information `#78A9FF`; warning amber `#F7BE62`; failure coral `#F67C83`.
- Typography: **Inter** or system Segoe UI, with tabular numerals for progress/duration and monospaced episode codes.
- Corners: 10–14px, lightweight borders, subtle hover fills, restrained shadows.
- Respect system reduced-motion preference; transitions approximately 100–180ms.
- Use descriptive tooltips and status labels **alongside** colors; never communicate state through color alone.
- Design at 1440×900, adapt to 1280×720 and smaller resizable windows without horizontal clipping; allow scrollable panels, not forced page-wide scrolling.

### 4.2 Main workspace (desktop)

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│  ◈ MuxFlow                                     [Import Folder] [Settings]  [—] [□] [×]         │
├─────────────────────────────────────────────────────────────────────────────────────────────────┤
│  Workspace    16 videos · 16 subtitles       ✓ 16 paired · 0 unmatched · 0 conflicts           │
│                                                                                                 │
│  ┌────────────────────────────────┐     →     ┌────────────────────────────────┐                 │
│  │  VIDEO LIBRARY          16     │  AUTO-PAIR│  SUBTITLE LIBRARY       16     │                 │
│  │  [+ Add Videos]  [Drop here]   │     →     │  [+ Add Subtitles] [Drop here]  │                 │
│  │  [Search] [Name ↑]             │           │  [Search] [Name ↑]             │                 │
│  │  01  S01E01.mkv    668 MB      │ ────────> │  01  S01E01.vtt    Sinhala     │                 │
│  │  02  S01E02.mkv    529 MB      │ ────────> │  02  S01E02.vtt    Sinhala     │                 │
│  │  03  S01E03.mkv    590 MB      │ ────────> │  03  S01E03.vtt    Sinhala     │                 │
│  │  ...                           │           │  ...                           │                 │
│  │  [Clear] [Remove selected]     │           │  [Clear] [Remove selected]     │                 │
│  └────────────────────────────────┘           └────────────────────────────────┘                 │
│                                                                                                 │
│  PAIR REVIEW    [All] [Matched] [Needs Review] [Unmatched]      [Auto Pair] [Manual Pair]        │
│  ✓ S01E01.mkv  ──→  S01E01.vtt       Exact episode match                       [Change]          │
│  ✓ S01E02.mkv  ──→  S01E02.vtt       Exact episode match                       [Change]          │
│  ! S01E03.mkv  ──→  (missing)        Subtitle required                       [Choose]           │
│                                                                                                 │
├─────────────────────────────────────────────────────────────────────────────────────────────────┤
│  Output: D:\Videos\Merged                  [Browse…]       Language: [Sinhala ▾]              │
│  Naming: [Series.S01E01.mkv ▾]       [ ] Subtitle default   [ ] Keep original subtitle tracks  │
│  15 ready · 1 needs attention                               [Merge Ready 15]                  │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

**Layout rules:**

- Desktop: two equal, independent-height import panels; a clear connecting arrow in the middle. Pair review is below them and is the source of truth before processing.
- Small windows: panels may stack with an obvious *Video → Subtitle* flow; pairing status and primary CTA remain visible.
- Sticky footer shows output folder, ready count, and merge CTA. Never hide the ability to cancel.
- File rows show truncated filename + full-path tooltip, episode chip, size (video) or language/format (subtitle), duplicate/error badges, and selection checkbox.
- Files are displayed in **natural episode order** (`E1, E2, ..., E9, E10`, not lexicographic `E1, E10, E2`). Sorting display must not silently change manually approved pairs.
- Native picker supports **multiple files in one selection**. Each panel also accepts drag-and-drop. Folder import scans only that folder by default; optional recursive scan must be explicitly enabled.
- Clear selection, remove one, remove many, re-import; duplicate path files should not create duplicate entries.
- A single video may have **multiple subtitle tracks** through an expanded row or manual multi-select, with per-track language and default selection. V1 minimum is one subtitle per video.

### 4.3 App states

1. **Empty state:** attractive illustration/icon, *Drop videos here* and *Drop subtitles here*, a secondary *Add Folder* action, and a three-step hint.
2. **Files imported:** counts, natural sorting, paired/unmatched status, easy manual correction.
3. **Ready:** summary confirmation, destination folder, video count, estimated output space with caveat, mode = remux.
4. **Merging:** switch to an in-app **Queue** view: currently active episode, real progress percentage if reported, elapsed time, remaining files, completed/failed counts. Include `Cancel Current`, `Stop After Current`, and `Retry Failed` as relevant.
5. **Finished:** completed list, failures with logs and actionable details, **Open Output Folder** and **Merge More** actions. No false success indication.

### 4.4 Pair review status labels

| Status | Meaning | Action |
|---|---|---|
| `Matched` | High-confidence, unique season + episode and compatible series | Ready |
| `Needs review` | Episode matches but series unclear, duplicates, or format issue | Review before this job |
| `Unmatched video` | No subtitle confidently identified | Choose subtitle or exclude |
| `Unused subtitle` | Subtitle imported but not assigned | Assign or remove |
| `Conflict` | One subtitle claimed by multiple videos / ambiguous duplicate | Resolve |
| `Unsupported` | Invalid file extension or failed probe | Explain, replace or exclude |

### 4.5 Keyboard & accessibility

- `Ctrl+O` add videos; `Ctrl+Shift+O` add subtitles; `Ctrl+Enter` merge ready jobs if valid; `Delete` remove selection; `Esc` close modal.
- All buttons reachable by Tab/Shift+Tab; high-contrast visible focus state; sensible ARIA labels.
- Drag/drop always has a button-based alternative.
- Never force users to memorize an icon; use text labels for primary actions.

---

## 5. Video/subtitle pairing engine

### 5.1 Supported examples

- `MFlix_Backstreet.Rookie.S01E09.x265.720p.mkv`
- `Backstreet.Rookie.S01E09.480p.NF.WEB-DL.vtt`
- `Backstreet Rookie - S01E10 [720p].mkv`
- `Backstreet.Rookie.1x11.si.srt`
- `Backstreet_Rookie_E12.ass`

All should be *parsed*; matching must remain conservative.

### 5.2 Import algorithm

1. Accept files and optional folders; reject unsupported extensions with explainable messages.
2. Normalize path identity on Windows for duplicate detection; keep original path/case for actual file access.
3. Extract actual file type, size, and metadata using backend inspection. Use `mkvmerge -J <file>` for recognized input tracks and validation when relevant; do not read entire movie into UI memory.
4. Parse filename: Unicode normalize, lowercase for comparison, replace separators (`.`, `_`, spaces, `-`) with word boundaries, remove known quality/source/release tags from **series-key calculation only**.
5. Extract season/episode with prioritized patterns: `S01E09`, `S1E9`, `1x09`, `Season 1 Episode 9`, `Ep09`; support zero-padded and non-zero-padded numbers. Do **not** interpret `1080p`, year `2025`, `x265`, or a release group numeric suffix as an episode.
6. Derive series key when available. Natural-sort by season integer, episode integer, then normalized name. Keep import order as separate metadata.
7. Generate unique pairs and flags without mutating already-manually-approved mappings.
8. Display unmatched/ambiguous cases for confirmation.

### 5.3 Matching rules (priority order)

**A. Exact semantic match (auto-approve):** same parsed `season`, `episode`, compatible normalized show/series name, only one available subtitle candidate. Example: MKV `...S01E09...` + VTT `...S01E09...`.

**B. Season+episode match, weak series identification:** mark **Needs Review**, never silently claim success when two shows or multiple season folders are mixed.

**C. Filename similarity / token match:** offer ranked suggestions in a dropdown but require explicit user confirmation if confidence is not unique.

**D. Position-based fallback:** *off by default*. If exactly N videos and N subtitles exist, user may choose `Pair by current order` after seeing a confirmation preview. This intentionally permits files without embedded episode numbers; it must not silently replace the A–C result.

**E. Manual pairing:** dropdown or drag-to-row to change specific pairs. One subtitle may be manually used for more than one video only after explicit confirmation; warn because duration/timing may not match.

**Important:** a `Matched` state requires **one unique, compatible candidate** and no collision. Each accepted pairing is saved as an explicit `{video_id, subtitle_ids[]}` association; later imports/sorts cannot silently reshuffle it.

### 5.4 Duration/timing

- Do not assume subtitles are synced solely because filename and episode match.
- Optional advanced setting: subtitle offset milliseconds (+/-) using MKVToolNix `--sync` for the external track, validated at engine level.
- Show original timing warning if subtitles cover a duration far outside the video duration, where metadata is available; this is advisory, not a destructive operation.

---

## 6. Backend modules and interfaces

### Rust module responsibilities

- `import_service`: sanitize and canonicalize selected paths, validate extensions, deduplicate, probe tracks.
- `episode_parser`: parse filename and normalize series, season, episode.
- `pairing_service`: deterministic confidence/matching; flag ambiguous results; manual overrides.
- `merge_service`: construct **argument array** (never a shell command string), invoke bundled `mkvmerge`, parse progress, handle cancellation, verify output.
- `queue_service`: serial jobs; transitions, progress events; stop-after-current, cancel active, retry failures.
- `settings_service`: output directory, naming, language, defaults; persist under app-local configuration directory.
- `diagnostics`: redact private paths from exported logs on request, check engine version, runtime dependencies, error details.

### Suggested Tauri commands

```ts
// Conceptual IPC contract; implement matching Rust serde types.
type FileKind = 'video' | 'subtitle';
type PairStatus = 'matched' | 'needs_review' | 'unmatched' | 'conflict' | 'unsupported';
type JobStatus = 'queued' | 'running' | 'completed' | 'failed' | 'canceled' | 'skipped';

type ImportedFile = {
  id: string;
  path: string;
  displayName: string;
  kind: FileKind;
  sizeBytes: number;
  season?: number;
  episode?: number;
  seriesKey?: string;
  mediaFormat: string;
  importIndex: number;
};

type Pair = {
  videoId: string;
  subtitleIds: string[];
  status: PairStatus;
  matchMethod: 'episode_exact' | 'episode_weak' | 'similarity' | 'manual' | 'order';
  reason?: string;
  manuallyApproved: boolean;
};

type MergeOptions = {
  outputDirectory: string;
  languageCode: string;        // e.g. sin
  markSubtitleDefault: boolean;
  preserveOriginalSubtitleTracks: boolean;
  collisionPolicy: 'skip' | 'rename' | 'ask';
  namingPattern: 'clean' | 'original';
};

type MergeProgressEvent = {
  jobId: string;
  status: JobStatus;
  percent?: number;          // only actual engine-reported progress
  message?: string;
  outputPath?: string;
  errorCode?: string;
};
```

Command names / events:

```text
import_files(paths, kind)           -> ImportedFile[]
import_folder(path, kind, recursive) -> ImportedFile[]
auto_pair(files, existing_pairs)     -> Pair[]
validate_plan(pairs, options)        -> ValidationResult
start_merge(pairs, options, preserve_completed) -> QueueSnapshot
cancel_job(job_id)                  -> void
stop_after_current()                -> void
get_queue_snapshot()                -> QueueSnapshot
get_engine_status()                 -> EngineStatus
get_settings() / save_settings()    -> Settings
open_output_folder()                -> void

Retry Failed calls `start_merge` with only failed pairs and preserves completed queue entries. Each retry job retains the previous failure message until the retry succeeds or fails again.

Event: muxflow://job-progress  -> MergeProgressEvent
Event: muxflow://queue-state   -> QueueSnapshot
Event: muxflow://merge-log     -> {jobId, level, message}
```

IPC types are illustrative; Rust commands and TypeScript should share generated or checked type definitions to avoid drift. Use monotonic queue generation IDs so stale events do not update a new session.

### Queue state machine

```mermaid
stateDiagram-v2
  [*] --> Queued
  Queued --> Running
  Queued --> Skipped
  Running --> Completed
  Running --> Failed
  Running --> Canceled
  Failed --> Queued: Retry
  Completed --> [*]
  Skipped --> [*]
```

**Pausing** means *stop after the current file* in V1. There is no promise of pausing and resuming at a precise byte offset in the active mux. Canceling an active job terminates the owned child process and cleans up its incomplete temporary output.

---

## 7. Merge engine integration

### 7.1 Core command design

For an external VTT file that contains track ID `0`, and after verifying the actual ID using `mkvmerge -J`, the conceptual argument sequence is:

```powershell
mkvmerge --gui-mode -o "Backstreet.Rookie.S01E09.partial.mkv" `
  "MFlix_Backstreet.Rookie.S01E09.x265.720p.mkv" `
  --language "0:sin" `
  --track-name "0:Sinhala" `
  --default-track-flag "0:yes" `
  "Backstreet.Rookie.S01E09.480p.NF.WEB-DL.vtt"
```

- Build and pass **argument arrays** in Rust: no interpolated PowerShell/cmd strings, shell escapes, `eval`, or unsanitized process execution.
- Options for a track are placed immediately **before the input file** they apply to.
- External `.vtt` is supported by MKVToolNix. Also accept `.srt`, `.ass`, `.ssa` when engine identification succeeds.
- For multiple subtitle files, append each with its own language, title and default flags; make at most one subtitle track default unless user intentionally specifies otherwise.
- Preserve original video/audio tracks, language metadata, and chapters by default. If excluding embedded source subtitle tracks is requested, first probe real input track IDs; then form correct selection args.
- `--gui-mode` emits machine-readable `#GUI#...` progress events. Parse according to actual tested MKVToolNix version; never invent progress or rely on a hard-coded textual translation. For log diagnostics, retain a bounded in-memory ring buffer of process stdout/stderr.
- `-J` (`--identification-format json --identify`) is useful before and after muxing to verify media tracks.
- Be aware default subtitles are **a metadata preference**; VLC/player language settings and embedded tracks may affect which subtitle is actually displayed. Users can change subtitle tracks in VLC.

### 7.2 Engine discovery & packaging strategy

**Development:** discover an installed MKVToolNix (`C:\Program Files\MKVToolNix\mkvmerge.exe`) or a configured absolute path. Check `--version` and probe a test sample.

**Release:** package an **approved compatible build** of `mkvmerge` as a Tauri sidecar, with any dependent DLL/runtime files deployed to valid locations. Respect the relevant third-party license terms and make license/source notices available in About/installer. Tauri's `externalBin` requires the platform target-triple naming convention (e.g. `mkvmerge-x86_64-pc-windows-msvc.exe`) for the binary source file. Determine whether the chosen MKVToolNix Windows build is portable with its runtime dependencies; do not claim portability without a clean-machine test.

Illustrative excerpt in `src-tauri/tauri.conf.json`:

```json
{
  "productName": "MuxFlow",
  "identifier": "app.muxflow.desktop",
  "bundle": {
    "active": true,
    "targets": ["nsis"],
    "externalBin": ["binaries/mkvmerge"],
    "windows": {
      "nsis": {
        "displayLanguageSelector": false
      }
    }
  }
}
```

This is a **configuration fragment**, not a complete ready-to-build Tauri config. Rust should own sidecar execution. An automated prebuild step should stage the exact engine and dependency payload for the target platform, record its version, verify checksums and license notices, and fail build if missing.

### 7.3 Transactional output rules

1. Verify input video and subtitle exist and are readable. Validate output folder writable and target source file not same as output.
2. Warn when output drive lacks sufficient free space; conservative estimate should consider roughly one complete remuxed output plus temporary overhead. Never assume actual size exactly equals source.
3. Resolve all collision choices (`skip`, unique suffix, or ask) **before writing**. No unprompted overwrite, even when re-running a job.
4. Write to a unique temporary file **within the final output directory**: `EpisodeName.<job-id>.partial.mkv`.
5. On successful process exit, run `mkvmerge -J` on temporary file and confirm expected video/audio/subtitle streams are present and that output is non-empty.
6. Rename temporary file to the final target path only if target still doesn't exist; use safe no-replace/atomic publish semantics where supported. If a race occurs, resolve collision instead of overwriting.
7. Delete owned temporary files only when explicitly created by MuxFlow and only after confirmed failure/cancellation, not arbitrary preexisting `.partial` files.
8. Mark job `Completed` only after final file exists and verification succeeds; output folder action should open this actual directory.

**Failure categories:** engine missing/failed to start; unsupported media format; invalid subtitle encoding; file locked; source missing; destination inaccessible; disk full; path too long; output collision; canceled; verification failed. Preserve source files and show useful next actions.

---

## 8. Directory layout

```text
muxflow/
├── ARCHITECTURE.md
├── README.md
├── LICENSE
├── THIRD_PARTY_NOTICES.md
├── package.json
├── pnpm-lock.yaml
├── vite.config.ts
├── index.html
├── src/
│   ├── app/App.tsx
│   ├── app/router.tsx
│   ├── app/theme.css
│   ├── components/ui/                  # shadcn/ui primitives
│   ├── components/workspace/
│   │   ├── VideoDropzone.tsx
│   │   ├── SubtitleDropzone.tsx
│   │   ├── FileList.tsx
│   │   ├── PairReview.tsx
│   │   ├── PairRow.tsx
│   │   └── MergeToolbar.tsx
│   ├── components/queue/
│   │   ├── MergeQueue.tsx
│   │   ├── JobProgressRow.tsx
│   │   └── CompletionSummary.tsx
│   ├── hooks/useFileImport.ts
│   ├── hooks/useMergeEvents.ts
│   ├── stores/workspaceStore.ts
│   ├── stores/queueStore.ts
│   ├── lib/tauriClient.ts
│   ├── lib/formatters.ts
│   └── types/contracts.ts
├── src-tauri/
│   ├── tauri.conf.json
│   ├── Cargo.toml
│   ├── build.rs
│   ├── capabilities/default.json
│   ├── icons/
│   ├── binaries/                     # CI-staged sidecar; no unreviewed binaries
│   ├── resources/                    # Licenses/dependency payload if needed
│   └── src/
│       ├── lib.rs
│       ├── commands.rs
│       ├── models.rs
│       ├── errors.rs
│       ├── import_service.rs
│       ├── episode_parser.rs
│       ├── pairing_service.rs
│       ├── merge_service.rs
│       ├── queue_service.rs
│       ├── settings_service.rs
│       └── diagnostics.rs
├── tests/fixtures/                 # tiny synthetic files only
├── scripts/stage-mkvtoolnix.ps1
├── scripts/build-windows.ps1
├── .github/workflows/windows-build.yml
└── docs/
    ├── UI_UX.md
    ├── TEST_PLAN.md
    ├── RELEASE.md
    └── CHANGELOG.md
```

---

## 9. Permissions, privacy, and security

- Run fully offline, no analytics/ads/account requirement; no remote URLs or hidden network requests.
- Use native multi-file dialogs and explicitly dropped files to collect path access. Backend validates paths and extensions again, independently of frontend checks.
- Keep Tauri v2 capability scope least-privileged: native dialog open/save, event subscription, and **only the app's predefined commands**. Do not enable general shell/OS execution from webview.
- For Rust sidecar execution, use Tauri's official API with a compiled-in sidecar identifier, fixed executable selection, and argument arrays. If using a shell plugin permission, grant **only** the specific sidecar's required spawn/execute permission, not broad arbitrary commands.
- Prevent recursive directory loops, symlink escapes on recursive import, excessively long nested folder scans, oversized log output, and UI hangs on invalid filenames.
- Never write into the input folder by default. Do not delete or alter source files.
- Escape display values and treat filenames as untrusted input. Do not render filenames as HTML.
- Keep error reports local by default; redact private absolute paths when copying/share-exporting logs.
- Verify engine downloads using trusted distribution source, pinned version, and checksums; document license obligations.
- Treat app updates/code signing as release concerns; unsigned installer may prompt Windows SmartScreen, so do not advertise zero-warning setup without signing/reputation.

---

## 10. Quality & testing plan

### Unit tests (Rust)

- Parse `S01E01`, `S01E09`, `S01E10`, `1x09`, `EP09`, variations in separators/case, and ignore `720p`, `1080p`, `x265`, dates.
- Natural order of episodes 1–16; do not lexicographically sort `E10` between `E1` and `E2`.
- Two different shows with the same `S01E01` must not cross-pair.
- Duplicate subtitles, missing subtitle, mixed seasons, repeated imports, ambiguous names, manual override preserved on subsequent imports.
- Unsupported format, non-UTF-8 paths, Unicode/Sinhala filenames, spaces and parentheses in paths.
- Destination equals source, overwrite attempts, path locks, no disk space and cancel behavior.

### UI tests

- Import 16 video + 16 subtitle items in separate bulk selects and via drag-and-drop.
- Show exact counts and pairing states without freezing the UI.
- Search/filter must not alter persistent pairing assignments.
- Manual pair/unpair, confirm by-order fallback, delete rows, clear list and re-import.
- Keyboard navigation, visible focus, reduced-motion and narrow-window layout.
- Accurate progress/status even after a route change or window minimize/restore.

### Real binary smoke tests (Windows)

1. Produce tiny legal/sample MKV video and a VTT with a known caption; mux using bundled binary.
2. Inspect resulting file with `mkvmerge -J`; verify expected video/audio/subtitle tracks and Sinhala language flag.
3. Open the file in VLC, enable subtitle, confirm actual visible timing and Unicode Sinhala rendering (fonts installed as appropriate).
4. Test mixed-case paths with whitespace/Unicode; run a multi-job queue; cancel a job; retry; test when output already exists.
5. Install generated **NSIS setup** on a clean Windows VM where MKVToolNix is *not* installed; prove the merged output works.
6. Uninstall and verify no unexpected source or output deletion.

### Performance targets (measure rather than claim)

- Responsive file list at 100–500 imported items; virtualize above a threshold.
- Pair computation should feel immediate for normal seasons (16–100 episodes).
- Memory should not scale with total video bytes; stream the mux through the sidecar.
- No video re-encode; output duration depends on storage performance.
- Track queue errors and actual elapsed time; never fabricate ETA.

### Acceptance scenario: Backstreet Rookie S01

**Given:** 16 MKVs (`S01E01`–`S01E16`) plus 16 VTTs in an arbitrary import order and with differing quality/release tags.
**When:** user bulk adds both sets, approves the auto pairing, chooses a new `Merged` directory, and presses `Merge All`.
**Then:** exactly 16 distinct, ordered `*.mkv` outputs appear. Each contains the original video/audio tracks and the matching VTT subtitle track; originals remain untouched; individual success/failure logs are available. The app warns on any unmapped/duplicate episode before processing.

---

## 11. Build and release pipeline

### Environment (Windows development machine)

- Node.js LTS, `pnpm` matching lockfile.
- Rust stable toolchain for `x86_64-pc-windows-msvc`.
- Microsoft C++ build tools / Windows SDK for Rust and Tauri; WebView2 runtime support per Tauri prerequisites.
- MKVToolNix build staged or installed for dev; NSIS bundling prerequisites installed by the Tauri toolchain as documented.
- Git repository + CI checks.

### Suggested commands

```powershell
# In the generated project root
pnpm install --frozen-lockfile
pnpm tauri dev

# After staging a verified mkvmerge engine and dependencies:
pnpm lint
pnpm test
cargo test --manifest-path src-tauri/Cargo.toml
pnpm tauri build --bundles nsis
```

**Expected packaging location** (exact product/version name depends on Tauri config):

```text
src-tauri/target/release/bundle/nsis/MuxFlow_<version>_x64-setup.exe
```

`src-tauri/target/release/muxflow.exe` may also be produced as an application executable, but **do not confuse that with a fully portable one-file application**; runtime assets and sidecar dependencies must still be available. The deliverable for this project is the **NSIS installer `.exe`**, which installs the main app and its bundled dependencies.

### CI/CD requirements

- GitHub Actions `windows-latest` build matrix initially `x86_64-pc-windows-msvc`.
- `pnpm` lockfile installation, lint, TS check, frontend tests, `cargo fmt --check`, `cargo clippy`, Rust tests.
- Stage pinned MKVToolNix binary/dependencies with checksum and notices in build script; fail on a missing binary.
- Build NSIS setup; upload exact produced setup file as workflow artifact; optionally publish GitHub Release once integration tests pass.
- Run engine smoke integration tests (small media fixture). Run full installer/uninstall smoke on clean VM before first public release.
- Add SHA-256 checksums and optional Authenticode code signing for public distribution.

---

## 12. Implementation phases and exit criteria

### Phase 0 — Bootstrap

Create Tauri v2 + React TS project; set app name, icons, dark theme, route structure, minimum permissions, native file dialogs, design tokens. **Exit:** `pnpm tauri dev` starts the real desktop window.

### Phase 1 — Professional UI

Build toolbar, video/subtitle import zones, dual lists, natural sorting and empty/loading/error states, responsive pair table, output controls. Use real state and real dialogs, not decorative nonfunctional buttons. **Exit:** 16+16 files import successfully and display in the correct episode order.

### Phase 2 — Pairing engine

Implement parsers, high-confidence unique auto matching, review states, manual override, order-based opt-in, duplicate detection and tests. **Exit:** the Backstreet Rookie fixture matches all 16 correctly irrespective of import order.

### Phase 3 — Real remux queue

Implement `mkvmerge` discovery, sidecar or approved dev binary, Rust queue, progress/cancel/stop-after-current/retry, non-overwrite output and verification. **Exit:** real VTT embedded in real MKV, visible in VLC; batch processing works offline.

### Phase 4 — Reliability & UX finish

Add failure states, diagnostics, saved preferences, filesystem edge cases, keyboard shortcuts, animation/accessibility polish, manual pairing and regressions. **Exit:** critical tests green and no destructive operation.

### Phase 5 — Windows `.exe` delivery

Bundle engine + dependencies legally and completely, stage with pinned checksums, produce NSIS installer and test on clean Windows without MKVToolNix installed. **Exit:** install → launch → import 16 pairs → merge → play → uninstall works. Provide final setup `.exe`, checksum, and build instructions.

---

## 13. Professional engineering conventions

- Use clear module boundaries and strong Rust enums/error types. Avoid one giant command handler or stateful frontend component.
- File headers: document purpose, ownership, notable caveats. Prefer meaningful public API docstrings; explain *why* and tricky behavior instead of commenting trivial lines. Do **not** add redundant author names/dates to each function: rely on Git history and changelog; include project license headers where required.
- Apply strict TS types and Clippy/rustfmt. Never use `any` to silence contract issues.
- Never swallow errors, fabricate progress or claim a merge succeeded before verification.
- Treat source paths as sensitive in logs and screenshots.
- Use semantic commits (`feat:`, `fix:`, `test:`, `docs:`, `refactor:`, `perf:`, `chore:`, `security:`); do feature work on a branch and submit a PR where a remote repository is configured.
- Keep documentation and tests updated with actual implementation, not generic aspirational descriptions.

---

## 14. Agent implementation brief — copy into coding assistant

> **Implement MuxFlow exactly as specified in `ARCHITECTURE.md`, not as a mockup.** Inspect the repository first. Build a real Windows Tauri v2 desktop app using React, TypeScript and Rust. The flagship user experience is a premium **Video list → Auto Pair → Subtitle list** workspace with bulk add, drag-and-drop, episode-aware natural order, manual correction, pair preview, batch merge queue, real progress and safe cancellation. Implement remuxing through a verified MKVToolNix `mkvmerge` integration without re-encoding; support MKV + VTT directly and verify the resulting selectable subtitle track. Do not invent successful merges or use fake UI data in production.
>
> Implement in phases with tests and validation after each phase. Use the architecture's matching rules, output safety requirements, Tauri least-privilege permissions and Windows installer acceptance checks. Bundle and test the engine's runtime dependencies and comply with third-party licenses. Build a real **NSIS Windows setup `.exe`** using `pnpm tauri build --bundles nsis` on a Windows build host or suitable Windows CI. Report the exact artifact path and SHA-256 only after the build actually succeeds. If the agent has no Windows build environment, leave a fully wired Windows CI workflow and do not falsely claim the `.exe` exists.
>
> Final deliverables: source code, updated docs, automated tests, actual merge smoke test results, and the installable Windows `.exe` (if the available environment permits building it). Do not overwrite or delete original media files.

---

## 15. References (official / primary)

- Tauri v2 Windows installer: https://v2.tauri.app/distribute/windows-installer/
- Tauri v2 external binaries / sidecars: https://v2.tauri.app/develop/sidecar/
- Tauri v2 dialog plugin (multi-select): https://v2.tauri.app/plugin/dialog/
- Tauri v2 plugin permissions: https://v2.tauri.app/learn/security/using-plugin-permissions/
- MKVToolNix official `mkvmerge` manual: https://mkvtoolnix.download/doc/mkvmerge.html
- MKVToolNix official downloads: https://mkvtoolnix.download/downloads.html

## 16. Implemented offline AI extension

The AI Subtitle Studio is a Rust-orchestrated extension of the existing desktop boundary. The WebView owns selection, settings, job rendering, and text review; Rust owns filesystem validation, tool discovery, subprocess lifecycle, job events, subtitle domain validation, persistence-ready job directories, and mux verification.

```mermaid
flowchart LR
    UI[AI Subtitle Studio] -->|typed Tauri command| JOB[Sequential AI worker]
    JOB --> PROBE[ffprobe media probe]
    JOB --> EXTRACT[ffmpeg 16 kHz mono WAV]
    EXTRACT --> ASR[whisper.cpp multilingual ASR]
    ASR --> SUB[Subtitle domain + SRT/VTT validator]
    SUB --> TRANS[Optional offline translator helper]
    TRANS --> SUB
    SUB --> EXPORT[Atomic subtitle export]
    EXPORT --> MUX[Existing mkvmerge verifier]
    JOB -->|muxflow://ai-job| UI
```

The implementation bundles the official whisper.cpp Windows x64 CPU runtime and a PyInstaller-built CTranslate2/SentencePiece translator executable, but does not bundle translation or Whisper model files. The model manager offers HTTPS downloads for the two verified Whisper ggml files and checksum-verifies them before atomic installation; NLLB is import-only because its current license is non-commercial. Capability discovery reports FFmpeg, ffprobe, whisper.cpp, the translator helper, mkvmerge, and discovered model readiness independently. The default worker is one heavy job at a time; cancellation sets a per-job flag and terminates the active Windows process tree. A translator helper must accept `--input-json` and `--output-json`, preserve segment count/order, and return text only; timestamps stay attached to source segments.

See [AI_SYSTEM.md](AI_SYSTEM.md) for runtime paths, model policy, the helper contract, official upstream references, and release blockers.

**Architectural decision summary:** build a small, offline, high-trust desktop app; make matching explainable and correct; use a Rust-managed `mkvmerge` engine with no default re-encoding; produce and verify a clean Windows NSIS setup installer before calling the product complete.
