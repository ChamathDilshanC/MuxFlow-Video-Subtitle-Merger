import type { MergeJob, Pair } from "./types";

export function getRetryablePairs(jobs: readonly MergeJob[], pairs: readonly Pair[]): Pair[] {
  const failedVideoIds = new Set(
    jobs.filter((job) => job.status === "failed").map((job) => job.videoId),
  );
  return pairs.filter(
    (pair) => failedVideoIds.has(pair.videoId) && pair.subtitleIds.length > 0,
  );
}
