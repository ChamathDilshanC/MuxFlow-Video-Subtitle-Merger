import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2,
  ChevronDown,
  BrainCircuit,
  Check,
  Cpu,
  Download,
  FolderOpen,
  HardDrive,
  Languages,
  LoaderCircle,
  Merge,
  Minus,
  Plus,
  RefreshCw,
  Search,
  Save,
  Settings as SettingsIcon,
  Square,
  Subtitles,
  Video,
  X,
} from "lucide-react";
import type {
  AiCapabilities,
  AiJobSnapshot,
  AiSubtitleOptions,
  EngineStatus,
  ImportedFile,
  MergeOptions,
  Pair,
  QueueSnapshot,
  Settings as SettingsModel,
  SubtitleSegment,
} from "./types";
import { getRetryablePairs } from "./queue";

const defaultSettings: SettingsModel = {
  outputDirectory: "",
  languageCode: "sin",
  markSubtitleDefault: true,
  preserveOriginalSubtitleTracks: false,
  collisionPolicy: "rename",
  namingPattern: "clean",
};

function formatBytes(bytes: number) {
  if (!bytes) return "0 MB";
  const mb = bytes / 1024 / 1024;
  return mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${mb.toFixed(0)} MB`;
}

function naturalName(file: ImportedFile) {
  return file.displayName.replace(/\.(mkv|mp4|srt|vtt|ass|ssa)$/i, "");
}

export default function App() {
  const [videos, setVideos] = useState<ImportedFile[]>([]);
  const [subtitles, setSubtitles] = useState<ImportedFile[]>([]);
  const [pairs, setPairs] = useState<Pair[]>([]);
  const [queue, setQueue] = useState<QueueSnapshot | null>(null);
  const [engine, setEngine] = useState<EngineStatus | null>(null);
  const [settings, setSettings] = useState<SettingsModel>(defaultSettings);
  const [search, setSearch] = useState("");
  const [mergeView, setMergeView] = useState(false);
  const [studioView, setStudioView] = useState(false);
  const [notice, setNotice] = useState("");

  useEffect(() => {
    void invoke<EngineStatus>("get_engine_status").then(setEngine).catch(() => setEngine({
      available: false,
      message: "Engine status unavailable",
    }));
    void invoke<SettingsModel>("get_settings").then(setSettings).catch(() => undefined);
  }, []);

  useEffect(() => {
    const unlistenProgress = listen<QueueSnapshot>("muxflow://queue-state", (event) => {
      setQueue(event.payload);
      setMergeView(true);
    });
    return () => {
      void unlistenProgress.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (!videos.length && !subtitles.length) {
      setPairs([]);
      return;
    }
    void invoke<Pair[]>("auto_pair", { videos, subtitles }).then(setPairs).catch((error) =>
      setNotice(String(error)),
    );
  }, [videos, subtitles]);

  const byId = useMemo(() => new Map([
    ...videos.map((file) => [file.id, file] as const),
    ...subtitles.map((file) => [file.id, file] as const),
  ]), [videos, subtitles]);

  const readyCount = pairs.filter((pair) =>
    pair.status === "matched" || (pair.status === "needs_review" && pair.subtitleIds.length > 0),
  ).length;
  const unmatchedCount = pairs.filter((pair) => pair.status === "unmatched").length;
  const conflictCount = pairs.filter((pair) => pair.status === "conflict").length;

  async function importFiles(kind: "video" | "subtitle") {
    try {
      const extensions = kind === "video"
        ? ["mkv", "mp4", "avi", "mov", "m4v", "webm"]
        : ["srt", "vtt", "ass", "ssa"];
      const selected = await open({
        multiple: true,
        directory: false,
        filters: [{ name: kind === "video" ? "Video files" : "Subtitle files", extensions }],
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      const imported = await invoke<ImportedFile[]>("import_files", { paths, kind });
      if (kind === "video") setVideos((current) => [...current, ...imported]);
      else setSubtitles((current) => [...current, ...imported]);
    } catch (error) {
      setNotice(String(error));
    }
  }

  async function importFolder() {
    try {
      const folder = await open({ directory: true, multiple: false });
      if (!folder) return;
      const imported = await invoke<ImportedFile[]>("import_folder", { path: folder, recursive: false });
      setVideos((current) => [...current, ...imported.filter((item) => item.kind === "video")]);
      setSubtitles((current) => [...current, ...imported.filter((item) => item.kind === "subtitle")]);
    } catch (error) {
      setNotice(String(error));
    }
  }

  async function chooseOutput() {
    const folder = await open({ directory: true, multiple: false });
    if (folder) setSettings((current) => ({ ...current, outputDirectory: folder }));
  }

  async function mergeAll() {
    if (!settings.outputDirectory) {
      setNotice("Choose an output folder before merging.");
      return;
    }
    const readyPairs = pairs.filter((pair) =>
      (pair.status === "matched" || pair.status === "needs_review") && pair.subtitleIds.length > 0,
    );
    if (!readyPairs.length) {
      setNotice("No ready pairs found.");
      return;
    }
    const options: MergeOptions = settings;
    try {
      const snapshot = await invoke<QueueSnapshot>("start_merge", {
        pairs: readyPairs,
        options,
        preserveCompleted: false,
      });
      setQueue(snapshot);
      setMergeView(true);
      await invoke("save_settings", { settings });
    } catch (error) {
      setNotice(String(error));
    }
  }

  async function cancelJob(jobId: string) {
    await invoke("cancel_job", { jobId }).catch((error) => setNotice(String(error)));
  }

  async function stopAfterCurrent() {
    await invoke("stop_after_current").catch((error) => setNotice(String(error)));
  }

  async function retryFailed() {
    const retryPairs = getRetryablePairs(queue?.jobs ?? [], pairs);
    if (!retryPairs.length) {
      setNotice("No failed pairs are available to retry.");
      return;
    }
    try {
      const snapshot = await invoke<QueueSnapshot>("start_merge", {
        pairs: retryPairs,
        options: settings,
        preserveCompleted: true,
      });
      setQueue(snapshot);
      setMergeView(true);
    } catch (error) {
      setNotice(String(error));
    }
  }

  function pairManually(videoId: string, subtitleId: string) {
    setPairs((current) => current.map((pair) => pair.videoId === videoId
      ? {
          ...pair,
          subtitleIds: subtitleId ? [subtitleId] : [],
          status: subtitleId ? "matched" : "unmatched",
          matchMethod: "manual",
          manuallyApproved: true,
          reason: subtitleId ? "Manual pairing confirmed" : "No subtitle assigned",
        }
      : pair,
    ));
  }

  function removePairVideo(videoId: string) {
    setVideos((current) => current.filter((item) => item.id !== videoId));
  }

  function handleDrop(kind: "video" | "subtitle", event: React.DragEvent) {
    event.preventDefault();
    const files = Array.from(event.dataTransfer.files);
    if (!files.length) return;
    const paths = files.map((file) => (file as File & { path?: string }).path).filter((path): path is string => Boolean(path));
    if (!paths.length) {
      setNotice("This build could not read dropped file paths. Use Add Files.");
      return;
    }
    void invoke<ImportedFile[]>("import_files", { paths, kind }).then((imported) => {
      if (kind === "video") setVideos((current) => [...current, ...imported]);
      else setSubtitles((current) => [...current, ...imported]);
    }).catch((error) => setNotice(String(error)));
  }

  const filteredVideos = videos.filter((file) => file.displayName.toLowerCase().includes(search.toLowerCase()));
  const filteredSubtitles = subtitles.filter((file) => file.displayName.toLowerCase().includes(search.toLowerCase()));

  return (
    <main className="app-shell">
      <header className="titlebar">
        <div className="brand"><img className="brand-mark" src="/muxflow-logo.svg" alt="" /><strong>MuxFlow</strong></div>
        <nav className="section-nav" aria-label="Workspace sections">
          <button className={!studioView ? "section-tab active" : "section-tab"} onClick={() => { setStudioView(false); setMergeView(false); }}>Merger</button>
          <button className={studioView ? "section-tab active" : "section-tab"} onClick={() => { setStudioView(true); setMergeView(false); }}>AI Subtitle Studio</button>
        </nav>
        <div className="header-actions">
          <button className="button ghost" onClick={importFolder}><FolderOpen size={16} /> Import Folder</button>
          <button className="icon-button" aria-label="Settings"><SettingsIcon size={17} /></button>
        </div>
      </header>

      {studioView ? (
        <AiSubtitleStudio
          videos={videos}
          outputDirectory={settings.outputDirectory}
          onAddVideos={() => void importFiles("video")}
          onChooseOutput={chooseOutput}
        />
      ) : !mergeView ? (
        <>
          <section className="workspace-summary">
            <div>
              <span className="eyebrow">Workspace</span>
              <strong>{videos.length} videos · {subtitles.length} subtitles</strong>
            </div>
            <div className="summary-chips">
              <span className="chip success">{pairs.filter((pair) => pair.status === "matched").length} matched</span>
              <span className="chip warning">{unmatchedCount + conflictCount} need attention</span>
            </div>
          </section>

          {notice && (
            <div className="notice">
              <span>{notice}</span>
              <button onClick={() => setNotice("")} aria-label="Dismiss"><X size={15} /></button>
            </div>
          )}

          <section className="import-grid">
            <FilePanel
              title="Videos"
              count={filteredVideos.length}
              kind="video"
              files={filteredVideos}
              icon={<Video size={18} />}
              onAdd={() => void importFiles("video")}
              onDrop={(event) => handleDrop("video", event)}
              onRemove={removePairVideo}
            />
            <div className="flow-arrow"><Merge size={18} /></div>
            <FilePanel
              title="Subtitles"
              count={filteredSubtitles.length}
              kind="subtitle"
              files={filteredSubtitles}
              icon={<Subtitles size={18} />}
              onAdd={() => void importFiles("subtitle")}
              onDrop={(event) => handleDrop("subtitle", event)}
              onRemove={(id) => setSubtitles((current) => current.filter((item) => item.id !== id))}
            />
          </section>

          <section className="pair-section">
            <div className="section-heading">
              <div>
                <span className="eyebrow">Pair review</span>
                <h2>{pairs.length ? `${readyCount} ready · ${unmatchedCount} unmatched` : "Waiting for files"}</h2>
              </div>
              <div className="toolbar">
                <div className="search"><Search size={15} /><input value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search" /></div>
                <button className="button ghost" onClick={() => setPairs((current) => [...current])}><RefreshCw size={15} /> Re-pair</button>
              </div>
            </div>

            <div className="pair-list">
              {pairs.length ? pairs.map((pair) => {
                const video = byId.get(pair.videoId);
                if (!video) return null;
                return (
                  <div className="pair-row" key={pair.videoId}>
                    <StatusIcon status={pair.status} />
                    <div className="pair-name">
                      <strong>{video.displayName}</strong>
                      <span>S{String(video.season ?? 0).padStart(2, "0")}E{String(video.episode ?? 0).padStart(2, "0")}</span>
                    </div>
                    <div className="pair-connector">→</div>
                    <select
                      value={pair.subtitleIds[0] ?? ""}
                      onChange={(event) => pairManually(pair.videoId, event.target.value)}
                      aria-label={`Subtitle for ${video.displayName}`}
                    >
                      <option value="">Choose subtitle</option>
                      {subtitles.map((subtitle) => <option value={subtitle.id} key={subtitle.id}>{subtitle.displayName}</option>)}
                    </select>
                    <span className={`status-text ${pair.status}`}>{pair.reason ?? pair.status}</span>
                  </div>
                );
              }) : (
                <div className="empty-pairs"><Merge size={20} /><span>Add videos and subtitles to begin pairing</span></div>
              )}
            </div>
          </section>

          <footer className="merge-footer">
            <div className="output-settings">
              <button className="output-button" onClick={() => void chooseOutput()}>
                <FolderOpen size={17} />
                <span><small>Output folder</small>{settings.outputDirectory || "Choose output folder"}</span>
                <ChevronDown size={15} />
              </button>
              <label className="language-select">
                <small>Subtitle language</small>
                <select value={settings.languageCode} onChange={(event) => setSettings((current) => ({ ...current, languageCode: event.target.value }))}>
                  <option value="sin">Sinhala</option>
                  <option value="eng">English</option>
                  <option value="tam">Tamil</option>
                  <option value="hin">Hindi</option>
                </select>
              </label>
            </div>
            <div className="merge-action">
              <span>{readyCount} ready · {unmatchedCount + conflictCount} need attention</span>
              <button className="button primary" disabled={!readyCount} onClick={() => void mergeAll()}>
                <Merge size={17} /> Merge Ready {readyCount}
              </button>
            </div>
          </footer>
        </>
      ) : (
        <QueueView
          queue={queue}
          onCancel={cancelJob}
          onStop={stopAfterCurrent}
          onRetry={retryFailed}
          onBack={() => setMergeView(false)}
        />
      )}
    </main>
  );
}

function AiSubtitleStudio({ videos, outputDirectory: initialOutputDirectory, onAddVideos, onChooseOutput }: {
  videos: ImportedFile[];
  outputDirectory: string;
  onAddVideos: () => void;
  onChooseOutput: () => Promise<void>;
}) {
  const [capabilities, setCapabilities] = useState<AiCapabilities | null>(null);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [sourceLanguage, setSourceLanguage] = useState("auto");
  const [targetLanguages, setTargetLanguages] = useState(["sin"]);
  const [modelId, setModelId] = useState("whisper-small");
  const [audioTrackIndex, setAudioTrackIndex] = useState(0);
  const [outputDirectory, setOutputDirectory] = useState(initialOutputDirectory);
  const [outputFormat, setOutputFormat] = useState<"srt" | "vtt">("srt");
  const [includeOriginal, setIncludeOriginal] = useState(true);
  const [muxOutput, setMuxOutput] = useState(false);
  const [threads, setThreads] = useState(4);
  const [probe, setProbe] = useState<{ audioTracks: { index: number; codec: string; language?: string; channels?: number }[] } | null>(null);
  const [jobs, setJobs] = useState<AiJobSnapshot[]>([]);
  const [selectedJobId, setSelectedJobId] = useState<string | null>(null);
  const [notice, setNotice] = useState("");

  const selectedVideos = videos.filter((video) => selectedIds.includes(video.id));
  const selectedVideo = selectedVideos[0];
  const asrModels = capabilities?.models.filter((model) => model.kind === "asr") ?? [];
  const selectedModel = asrModels.find((model) => model.id === modelId) ?? asrModels[0];
  const translationNeeded = sourceLanguage === "auto" || targetLanguages.some((target) => target !== sourceLanguage);
  const canGenerate = Boolean(
    selectedVideos.length && outputDirectory && capabilities?.ffmpeg.available && capabilities.ffprobe.available &&
    capabilities.whisper.available && selectedModel?.ready && (!translationNeeded || capabilities.translator.available),
  );
  const selectedJob = jobs.find((job) => job.id === selectedJobId) ?? jobs.find((job) => job.status === "completed");

  useEffect(() => {
    void invoke<AiCapabilities>("get_ai_capabilities_command").then((value) => {
      setCapabilities(value);
      setThreads(value.recommendedThreads);
      const ready = value.models.find((model) => model.kind === "asr" && model.ready);
      if (ready) setModelId(ready.id);
    }).catch((error) => setNotice(String(error)));
  }, []);

  useEffect(() => {
    setOutputDirectory(initialOutputDirectory);
  }, [initialOutputDirectory]);

  useEffect(() => {
    if (!videos.length) {
      setSelectedIds([]);
      return;
    }
    setSelectedIds((current) => current.length ? current.filter((id) => videos.some((video) => video.id === id)) : videos.map((video) => video.id));
  }, [videos]);

  useEffect(() => {
    if (!selectedVideo) {
      setProbe(null);
      return;
    }
    void invoke<{ audioTracks: { index: number; codec: string; language?: string; channels?: number }[] }>("probe_media", { path: selectedVideo.path })
      .then((value) => { setProbe(value); setAudioTrackIndex(value.audioTracks[0]?.index ?? 0); })
      .catch((error) => setNotice(String(error)));
  }, [selectedVideo?.path]);

  useEffect(() => {
    const unlisten = listen<AiJobSnapshot>("muxflow://ai-job", (event) => {
      setJobs((current) => {
        const existing = current.findIndex((job) => job.id === event.payload.id);
        if (existing < 0) return [...current, event.payload];
        return current.map((job) => job.id === event.payload.id ? event.payload : job);
      });
      setSelectedJobId(event.payload.id);
    });
    return () => { void unlisten.then((fn) => fn()); };
  }, []);

  async function generate() {
    if (!canGenerate || !capabilities || !selectedModel) return;
    const options: AiSubtitleOptions = {
      audioTrackIndex,
      sourceLanguage,
      targetLanguages,
      modelId: selectedModel.id,
      outputDirectory,
      outputFormat,
      includeOriginal,
      muxOutput,
      preserveOriginalSubtitleTracks: true,
      defaultLanguage: targetLanguages[0],
      cpuThreads: threads,
    };
    try {
      const created = await invoke<AiJobSnapshot[]>("start_ai_batch", { videoPaths: selectedVideos.map((video) => video.path), options });
      setJobs((current) => [...current.filter((job) => !created.some((item) => item.id === job.id)), ...created]);
    } catch (error) {
      setNotice(String(error));
    }
  }

  async function importModel(kind: "asr" | "translation") {
    try {
      const path = await open({ directory: kind === "translation", multiple: false, filters: kind === "asr" ? [{ name: "Whisper model", extensions: ["bin"] }] : undefined });
      if (!path || Array.isArray(path)) return;
      await invoke("import_ai_model", { sourcePath: path, kind });
      setCapabilities(await invoke<AiCapabilities>("get_ai_capabilities_command"));
    } catch (error) {
      setNotice(String(error));
    }
  }

  async function downloadModel(id: "whisper-small" | "whisper-base") {
    setNotice("Downloading and verifying the official Whisper model…");
    try {
      await invoke("download_ai_model", { modelId: id });
      setCapabilities(await invoke<AiCapabilities>("get_ai_capabilities_command"));
      setModelId(id);
      setNotice(`${id === "whisper-small" ? "Whisper Small" : "Whisper Base"} is installed and checksum-verified.`);
    } catch (error) {
      setNotice(String(error));
    }
  }

  async function exportEdited(job: AiJobSnapshot, segments: SubtitleSegment[]) {
    if (!outputDirectory) return;
    const base = job.videoPath.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") ?? "subtitle";
    const path = `${outputDirectory}\\${base}.${job.sourceLanguage ?? "und"}.${outputFormat}`;
    try {
      await invoke("export_subtitle", { format: outputFormat, path, segments });
      setNotice(`Saved ${path}`);
    } catch (error) {
      setNotice(String(error));
    }
  }

  return (
    <section className="studio-page">
      {notice && <div className="notice studio-notice"><span>{notice}</span><button onClick={() => setNotice("")} aria-label="Dismiss"><X size={15} /></button></div>}
      <div className="studio-header">
        <div><span className="eyebrow">Offline workspace</span><h1>AI Subtitle Studio</h1><p>Local transcription, optional local translation, and soft-track muxing. No cloud API is used.</p></div>
        <div className="studio-actions"><button className="button ghost" onClick={onAddVideos}><Plus size={15} /> Add videos</button><button className="button primary" disabled={!canGenerate} onClick={() => void generate()}><BrainCircuit size={16} /> Generate &amp; Merge All</button></div>
      </div>
      <div className="studio-grid">
        <section className="studio-panel queue-panel">
          <div className="panel-heading"><div><Video size={17} /><strong>Video queue</strong><span>{videos.length}</span></div><button className="button small" onClick={onAddVideos}><Plus size={14} /> Add</button></div>
          <div className="studio-video-list">{videos.length ? videos.map((video) => <label className="studio-video-row" key={video.id}><input type="checkbox" checked={selectedIds.includes(video.id)} onChange={(event) => setSelectedIds((current) => event.target.checked ? [...current, video.id] : current.filter((id) => id !== video.id))} /><span className="file-name"><strong>{video.displayName}</strong><span>{video.season ? `S${String(video.season).padStart(2, "0")}E${String(video.episode).padStart(2, "0")}` : video.mediaFormat}</span></span><span className="file-size">{formatBytes(video.sizeBytes)}</span></label>) : <div className="studio-empty"><Video size={22} /><span>Add a video to begin</span></div>}</div>
          <div className="studio-queue-footer"><span>{selectedVideos.length} selected</span><button className="button ghost small" onClick={() => setSelectedIds(videos.map((video) => video.id))}>Select all</button></div>
        </section>
        <section className="studio-panel settings-panel">
          <div className="studio-panel-title"><div><Languages size={17} /><strong>Generation settings</strong></div><span className={translationNeeded && !capabilities?.translator.available ? "availability blocked" : "availability ready"}>{translationNeeded && !capabilities?.translator.available ? "Translation unavailable" : "Local pipeline"}</span></div>
          <div className="form-grid">
            <label><span>Audio track</span><select value={audioTrackIndex} onChange={(event) => setAudioTrackIndex(Number(event.target.value))} disabled={!probe?.audioTracks.length}>{probe?.audioTracks.length ? probe.audioTracks.map((track) => <option value={track.index} key={track.index}>Track {track.index + 1} · {track.codec}{track.language ? ` · ${track.language}` : ""}</option>) : <option>No audio detected</option>}</select></label>
            <label><span>Source language</span><select value={sourceLanguage} onChange={(event) => setSourceLanguage(event.target.value)}><option value="auto">Auto detect</option>{capabilities?.languages.map((language) => <option value={language.code} key={language.code}>{language.label}</option>)}</select></label>
            <label><span>Whisper model</span><select value={selectedModel?.id ?? modelId} onChange={(event) => setModelId(event.target.value)}>{asrModels.map((model) => <option value={model.id} key={model.id}>{model.name}{model.ready ? " · ready" : " · import required"}</option>)}</select></label>
            <label><span>Subtitle format</span><select value={outputFormat} onChange={(event) => setOutputFormat(event.target.value as "srt" | "vtt")}><option value="srt">SRT</option><option value="vtt">WebVTT</option></select></label>
          </div>
          <div className="language-picker"><span>Target languages</span><div>{capabilities?.languages.map((language) => <label className={targetLanguages.includes(language.code) ? "language-pill selected" : "language-pill"} key={language.code}><input type="checkbox" checked={targetLanguages.includes(language.code)} onChange={() => setTargetLanguages((current) => current.includes(language.code) ? current.filter((code) => code !== language.code) : [...current, language.code])} />{language.label}</label>)}</div></div>
          <div className="studio-options"><label className="check-option"><input type="checkbox" checked={includeOriginal} onChange={(event) => setIncludeOriginal(event.target.checked)} /><span>Keep original-language subtitles</span></label><label className="check-option"><input type="checkbox" checked={muxOutput} onChange={(event) => setMuxOutput(event.target.checked)} /><span>Embed soft tracks into MKV</span></label></div>
          <div className="resource-control"><Cpu size={15} /><label><span>CPU threads: {threads}</span><input type="range" min="1" max={Math.max(1, capabilities?.recommendedThreads ?? 6)} value={threads} onChange={(event) => setThreads(Number(event.target.value))} /></label><small>One heavy job at a time on the CPU baseline.</small></div>
          <button className="output-button studio-output" onClick={() => void onChooseOutput()}><FolderOpen size={17} /><span><small>Output folder</small>{outputDirectory || "Choose output folder"}</span><ChevronDown size={15} /></button>
          <div className="model-actions"><button className="button ghost small" onClick={() => void downloadModel("whisper-small")}><Download size={14} /> Download Small</button><button className="button ghost small" onClick={() => void downloadModel("whisper-base")}><Download size={14} /> Download Base</button><button className="button ghost small" onClick={() => void importModel("asr")}><HardDrive size={14} /> Import Whisper</button><button className="button ghost small" onClick={() => void importModel("translation")}><HardDrive size={14} /> Import translator</button></div>
        </section>
      </div>
      <section className="studio-panel job-panel"><div className="studio-panel-title"><div><LoaderCircle size={17} /><strong>Generation jobs</strong></div><span>{jobs.filter((job) => job.status === "completed").length} completed · {jobs.filter((job) => job.status === "failed").length} failed</span></div><div className="ai-job-list">{jobs.length ? jobs.map((job) => <div className="ai-job-row" key={job.id}><StatusIcon status={job.status === "completed" ? "matched" : job.status === "failed" ? "conflict" : "needs_review"} /><div className="queue-name"><strong>{job.videoPath.split(/[\\/]/).pop()}</strong><span>{job.stage} · {job.message}</span>{job.lastError && <span className="status-text unmatched">{job.lastError}</span>}</div><div className="progress-track"><div style={{ width: `${job.percent ?? 0}%` }} /></div><strong className="progress-value">{job.percent === undefined ? job.status : `${job.percent}%`}</strong>{["queued", "running"].includes(job.status) && <button className="icon-button" onClick={() => void invoke("cancel_ai_job", { jobId: job.id })} aria-label="Cancel generation"><Square size={14} /></button>}</div>) : <div className="studio-empty"><BrainCircuit size={22} /><span>Generated jobs will appear here with actual backend stage updates</span></div>}</div></section>
      {selectedJob?.segments && <SubtitleEditor job={selectedJob} outputFormat={outputFormat} onExport={exportEdited} />}
      <div className="capability-strip"><span><span className={capabilities?.ffmpeg.available ? "dot ready" : "dot"} />FFmpeg {capabilities?.ffmpeg.available ? "ready" : "missing"}</span><span><span className={capabilities?.whisper.available ? "dot ready" : "dot"} />whisper.cpp {capabilities?.whisper.available ? "ready" : "missing"}</span><span><span className={capabilities?.translator.available ? "dot ready" : "dot"} />Offline translation {capabilities?.translator.available ? "ready" : "optional / not installed"}</span><span><span className={capabilities?.mkvmerge.available ? "dot ready" : "dot"} />mkvmerge {capabilities?.mkvmerge.available ? "ready" : "missing"}</span></div>
    </section>
  );
}

function SubtitleEditor({ job, outputFormat, onExport }: { job: AiJobSnapshot; outputFormat: "srt" | "vtt"; onExport: (job: AiJobSnapshot, segments: SubtitleSegment[]) => Promise<void> }) {
  const [segments, setSegments] = useState(job.segments ?? []);
  useEffect(() => setSegments(job.segments ?? []), [job.id, job.segments]);
  return <section className="studio-panel editor-panel"><div className="studio-panel-title"><div><Save size={17} /><strong>Subtitle review</strong></div><button className="button small" onClick={() => void onExport(job, segments)}><Save size={14} /> Export {outputFormat.toUpperCase()}</button></div><p className="editor-hint">Edit text only; original timestamps remain attached to the source speech segments.</p><div className="subtitle-editor">{segments.map((segment, index) => <div className="subtitle-edit-row" key={segment.id}><span>{index + 1}</span><code>{formatEditorTime(segment.startMs)} → {formatEditorTime(segment.endMs)}</code><textarea value={segment.text} onChange={(event) => setSegments((current) => current.map((item) => item.id === segment.id ? { ...item, text: event.target.value } : item))} rows={2} /></div>)}</div></section>;
}

function formatEditorTime(milliseconds: number) { const totalSeconds = Math.floor(milliseconds / 1000); const hours = Math.floor(totalSeconds / 3600); const minutes = Math.floor((totalSeconds % 3600) / 60); const seconds = totalSeconds % 60; return `${String(hours).padStart(2, "0")} : ${String(minutes).padStart(2, "0")} : ${String(seconds).padStart(2, "0")}`; }

function FilePanel({ title, count, kind, files, icon, onAdd, onDrop, onRemove }: {
  title: string;
  count: number;
  kind: "video" | "subtitle";
  files: ImportedFile[];
  icon: React.ReactNode;
  onAdd: () => void;
  onDrop: (event: React.DragEvent) => void;
  onRemove: (id: string) => void;
}) {
  return (
    <section className="file-panel" onDragOver={(event) => event.preventDefault()} onDrop={onDrop}>
      <div className="panel-heading">
        <div>{icon}<strong>{title}</strong><span>{count}</span></div>
        <button className="button small" onClick={onAdd}><Plus size={14} /> Add {kind === "video" ? "Videos" : "Subtitles"}</button>
      </div>
      <div className="file-list">
        {files.length ? files.map((file, index) => (
          <div className="file-row" key={file.id} title={file.path}>
            <span className="row-index">{String(index + 1).padStart(2, "0")}</span>
            <div className="file-name"><strong>{naturalName(file)}</strong><span>{file.season ? `S${String(file.season).padStart(2, "0")}E${String(file.episode).padStart(2, "0")}` : file.mediaFormat}</span></div>
            <span className="file-size">{kind === "video" ? formatBytes(file.sizeBytes) : file.mediaFormat}</span>
            <button className="row-remove" aria-label={`Remove ${file.displayName}`} onClick={() => onRemove(file.id)}><X size={14} /></button>
          </div>
        )) : (
          <div className="drop-empty"><div>{icon}</div><strong>Drop {kind === "video" ? "videos" : "subtitles"} here</strong><span>or use the add button</span></div>
        )}
      </div>
    </section>
  );
}

function StatusIcon({ status }: { status: Pair["status"] }) {
  if (status === "matched") return <CheckCircle2 className="status-icon matched" size={18} />;
  if (status === "unmatched") return <Minus className="status-icon unmatched" size={18} />;
  return <Minus className="status-icon review" size={18} />;
}

function QueueView({ queue, onCancel, onStop, onRetry, onBack }: {
  queue: QueueSnapshot | null;
  onCancel: (id: string) => void;
  onStop: () => void;
  onRetry: () => void;
  onBack: () => void;
}) {
  const jobs = queue?.jobs ?? [];
  const completed = jobs.filter((job) => job.status === "completed").length;
  const failed = jobs.filter((job) => job.status === "failed").length;
  const running = jobs.find((job) => job.status === "running");
  return (
    <section className="queue-page">
      <div className="queue-header">
        <div><span className="eyebrow">Merge queue</span><h1>{running ? "Merging in progress" : `${completed} completed`}</h1></div>
        <button className="button ghost" onClick={onBack}>Back to workspace</button>
      </div>
      <div className="queue-summary">
        <div><span>Completed</span><strong>{completed}</strong></div>
        <div><span>Failed</span><strong>{failed}</strong></div>
        <div><span>Remaining</span><strong>{jobs.filter((job) => job.status === "queued").length}</strong></div>
      </div>
      <div className="queue-list">
        {jobs.map((job) => (
          <div className="queue-row" key={job.id}>
            <StatusIcon status={job.status === "completed" ? "matched" : job.status === "failed" ? "conflict" : "needs_review"} />
            <div className="queue-name">
              <strong>{job.videoId}</strong>
              <span>{job.message ?? job.status}</span>
              {job.lastError && ["queued", "running"].includes(job.status) && (
                <span title={job.lastError}>Previous failure: {job.lastError}</span>
              )}
            </div>
            <div className="progress-track"><div style={{ width: `${job.percent ?? (job.status === "completed" ? 100 : 0)}%` }} /></div>
            <strong className="progress-value">{job.status === "running" && job.percent !== undefined ? `${job.percent}%` : job.status}</strong>
            {job.status === "running" && <button className="icon-button" onClick={() => onCancel(job.id)} aria-label="Cancel current job"><Square size={14} /></button>}
          </div>
        ))}
      </div>
      <div className="queue-actions">
        {running && <button className="button warning" onClick={onStop}>Stop After Current</button>}
        {failed > 0 && <button className="button ghost" onClick={onRetry}>Retry Failed</button>}
      </div>
    </section>
  );
}
