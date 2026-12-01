import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2,
  ChevronDown,
  FolderOpen,
  Merge,
  Minus,
  Plus,
  RefreshCw,
  Search,
  Settings as SettingsIcon,
  Square,
  Subtitles,
  Video,
  X,
} from "lucide-react";
import type { EngineStatus, ImportedFile, MergeOptions, Pair, QueueSnapshot, Settings as SettingsModel } from "./types";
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
        <div className="header-actions">
          <button className="button ghost" onClick={importFolder}><FolderOpen size={16} /> Import Folder</button>
          <button className="icon-button" aria-label="Settings"><SettingsIcon size={17} /></button>
        </div>
      </header>

      {!mergeView ? (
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
