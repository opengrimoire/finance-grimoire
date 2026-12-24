import type { ListState, Problem } from "$lib/backend";

/** Problems of the network. They are normal as long as the list on this device is good. */
const OFFLINE: readonly Problem[] = ["connection", "server"];
/** Another try cannot solve these. */
const FINAL: readonly Problem[] = ["no_source", "newer_app"];

/** Chooses the one thing to say about the list, or nothing when all is well. */
export function noticeOf({ list, problem }: ListState): Problem | undefined {
  const isOffline = problem === null || OFFLINE.includes(problem);
  if (list === null || !isOffline) return problem ?? undefined;
  if (list.revoked) return "revoked";
  return list.expired ? "expired" : undefined;
}

export const canRetry = (problem: Problem): boolean => !FINAL.includes(problem);

/** Tells whether a failed download can be forgotten. A second app may change nothing. */
export const canGiveUp = (problem: Problem): boolean => problem !== "other_app";
