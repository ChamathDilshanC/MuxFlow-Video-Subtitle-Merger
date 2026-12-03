export type FileKind = "video" | "subtitle";

export type PairStatus = "matched" | "needs_review" | "unmatched" | "conflict" | "unsupported";

export interface ImportedFile {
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
}

export interface Pair {
  videoId: string;
  subtitleIds: string[];
  status: PairStatus;
  matchMethod: "episode_exact" | "episode_weak" | "similarity" | "manual" | "order";
  reason?: string;
  manuallyApproved: boolean;
}

export interface MergeOptions {
  outputDirectory: string;
  languageCode: string;
  markSubtitleDefault: boolean;
  preserveOriginalSubtitleTracks: boolean;
  collisionPolicy: "skip" | "rename" | "ask";
  namingPattern: "clean" | "original";
}

export type JobStatus = "queued" | "running" | "completed" | "failed" | "canceled" | "skipped";

export interface MergeJob {
  id: string;
  videoId: string;
  status: JobStatus;
  percent?: number;
  message?: string;
  outputPath?: string;
  errorCode?: string;
  lastError?: string;
}

export interface QueueSnapshot {
  jobs: MergeJob[];
  stopAfterCurrent: boolean;
  canceled: boolean;
}

export interface EngineStatus {
  available: boolean;
  path?: string;
  version?: string;
  message: string;
}

export interface Settings {
  outputDirectory: string;
  languageCode: string;
  markSubtitleDefault: boolean;
  preserveOriginalSubtitleTracks: boolean;
  collisionPolicy: "skip" | "rename" | "ask";
  namingPattern: "clean" | "original";
}

export interface ToolStatus {
  available: boolean;
  path?: string;
  version?: string;
  message: string;
}

export interface LanguageOption {
  code: string;
  label: string;
  whisperCode: string;
  nllbCode: string;
}

export interface AiModelStatus {
  id: string;
  kind: "asr" | "translation";
  name: string;
  installed: boolean;
  ready: boolean;
  languages: string[];
  license: string;
  source: string;
  path?: string;
  sizeBytes?: number;
  ramEstimate: string;
  message: string;
}

export interface AiCapabilities {
  ffmpeg: ToolStatus;
  ffprobe: ToolStatus;
  whisper: ToolStatus;
  translator: ToolStatus;
  mkvmerge: ToolStatus;
  models: AiModelStatus[];
  languages: LanguageOption[];
  recommendedThreads: number;
}

export interface AudioTrack {
  index: number;
  codec: string;
  language?: string;
  channels?: number;
  sampleRate?: number;
}

export interface MediaProbe {
  durationMs?: number;
  audioTracks: AudioTrack[];
}

export interface SubtitleSegment {
  id: string;
  startMs: number;
  endMs: number;
  sourceText: string;
  text: string;
}

export interface AiSubtitleOptions {
  audioTrackIndex?: number;
  sourceLanguage: string;
  targetLanguages: string[];
  modelId: string;
  translationModelId?: string;
  outputDirectory: string;
  outputFormat: "srt" | "vtt";
  includeOriginal: boolean;
  muxOutput: boolean;
  preserveOriginalSubtitleTracks: boolean;
  defaultLanguage?: string;
  cpuThreads: number;
}

export type AiJobStatus = "queued" | "running" | "completed" | "failed" | "canceled";

export interface AiJobSnapshot {
  id: string;
  videoPath: string;
  status: AiJobStatus;
  stage: string;
  percent?: number;
  message: string;
  sourceLanguage?: string;
  targetLanguages: string[];
  subtitlePaths: string[];
  outputPaths: string[];
  segments?: SubtitleSegment[];
  errorCode?: string;
  lastError?: string;
}
