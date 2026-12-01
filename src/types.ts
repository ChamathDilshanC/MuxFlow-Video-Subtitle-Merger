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
