import { describe, expect, it } from "vitest";
import { getRetryablePairs } from "./queue";
import type { MergeJob, Pair } from "./types";

function job(videoId: string, status: MergeJob["status"]): MergeJob {
  return { id: `job-${videoId}`, videoId, status };
}

function pair(videoId: string, subtitleIds: string[]): Pair {
  return {
    videoId,
    subtitleIds,
    status: "matched",
    matchMethod: "manual",
    manuallyApproved: true,
  };
}

describe("getRetryablePairs", () => {
  it("selects only failed jobs with an assigned subtitle", () => {
    const failedPair = pair("failed", ["subtitle-failed"]);
    const completedPair = pair("completed", ["subtitle-completed"]);
    const unmatchedPair = pair("unmatched", []);

    expect(
      getRetryablePairs(
        [job("failed", "failed"), job("completed", "completed"), job("unmatched", "failed")],
        [failedPair, completedPair, unmatchedPair],
      ),
    ).toEqual([failedPair]);
  });
});
