import type { ListProblem, ListState } from "$lib/backend";

/** What the user should know about the list of data. */
export type ListNotice = ListProblem | "revoked";

/** Problems of the network. They are normal as long as the list on this device is good. */
const OFFLINE: readonly ListProblem[] = ["connection", "server"];
/** Another try cannot solve these. */
const FINAL: readonly ListNotice[] = ["no_source", "newer_app"];

/** Chooses the one thing to say about the list, or nothing when all is well. */
export function noticeOf({ list, problem }: ListState): ListNotice | undefined {
  const isOffline = problem === null || OFFLINE.includes(problem);
  if (list === null || !isOffline) return problem ?? undefined;
  if (list.revoked) return "revoked";
  return list.expired ? "expired" : undefined;
}

export const canRetry = (notice: ListNotice): boolean => !FINAL.includes(notice);
