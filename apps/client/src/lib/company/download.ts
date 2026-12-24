import type { CompanyStatus, Problem } from "$lib/backend";
import type { Companies } from "$lib/data/companies.svelte";
import { canGiveUp, canRetry } from "$lib/data/notice";
import { words } from "$lib/texts/index.svelte";

/** Something that the user can do with the files of a company. */
export interface Action {
  readonly label: string;
  readonly run: () => void;
}

export const isActive = ({ step }: CompanyStatus): boolean =>
  step.name === "waiting" || step.name === "downloading";

/** Says how far a download is, or nothing when there is none. */
export function progressOf({ step, done, size }: CompanyStatus): string {
  const t = words.t.companies;
  if (step.name === "waiting") return t.waiting;
  if (step.name === "downloading") return t.progress(words.format.size(done), words.format.size(size));
  return "";
}

/** Says why the last download failed, or nothing when it did not. */
export function failureOf({ step }: CompanyStatus): string {
  if (step.name !== "failed") return "";
  const { problem } = step;
  const own: Partial<Record<Problem, string>> = words.t.companies.problems;
  if (problem === "expired") return words.t.list.expired(undefined);
  return own[problem] ?? words.t.list[problem];
}

/** Lists what the user can do. The first download is not here, because each place offers it in its own way. */
export function actionsOf(company: CompanyStatus, companies: Companies): readonly Action[] {
  const { id, step, ready, size } = company;
  const t = words.t.companies;
  const download = (): void => {
    companies.download(id);
  };
  const cancelling: Action = {
    label: t.cancel,
    run: () => {
      companies.cancel(id);
    },
  };
  if (isActive(company)) return [cancelling];
  if (step.name === "failed")
    return [
      ...(canRetry(step.problem) ? [{ label: words.t.problems.retry, run: download }] : []),
      ...(canGiveUp(step.problem) ? [cancelling] : []),
    ];
  return ready && size > 0 ? [{ label: t.update(words.format.size(size)), run: download }] : [];
}
