import type { Attachment } from "svelte/attachments";
import { HOVER_DELAY } from "$lib/parts/tooltip";
import type { WithFormula } from "$lib/source/sentence";
import type { Explanation } from "$lib/texts/explanations/en";

/** Time that the pointer has to go from a term to its explanation, in milliseconds. */
const LEAVE_DELAY = 200;
/** Keys that use the element of a term. What they open or change has to stay visible. */
const USED_KEYS: ReadonlySet<string> = new Set([
  "Enter",
  " ",
  "ArrowUp",
  "ArrowDown",
  "ArrowLeft",
  "ArrowRight",
]);

/** A real number with its formula, as an example of a calculation. */
export interface Example {
  readonly label: string;
  readonly figure: WithFormula;
}

/** What the app can say about a term. */
export interface Topic {
  readonly text: Explanation;
  /** How it is calculated, in words. */
  readonly how?: string | undefined;
  /** How it is calculated, with the numbers of the company. A reported number has none. */
  readonly example?: (() => Promise<Example | undefined>) | undefined;
}

/** The term that is explained now. */
interface Open {
  /** The element that has the focus of the term, such as a cell or a button. The surface stands beside it. */
  readonly host: HTMLElement;
  readonly topic: Topic;
}

/** The only explanation that can be open. It belongs to no term, so it can stand above all of them. */
class Explainer {
  open = $state.raw<Open>();
  /** A term with the focus has its description for a screen reader before the surface shows. */
  isShown = $state(false);
  example = $state.raw<Example>();
  /** The term whose explanation shows soon. */
  #next: { readonly host: HTMLElement; readonly timer: ReturnType<typeof setTimeout> } | undefined;
  #closing: ReturnType<typeof setTimeout> | undefined;

  isOf(host: HTMLElement): boolean {
    return this.open?.host === host;
  }

  /** The pointer rests on a term. */
  enter(host: HTMLElement, topic: Topic): void {
    this.#cancel();
    if (this.isOf(host)) this.keep();
    if (this.isOf(host) && this.isShown) return;
    this.#showSoon(host, topic);
  }

  /** The keyboard is on a term. The surface waits, because the arrow keys can go on to the next one. */
  focus(host: HTMLElement, topic: Topic): void {
    this.close();
    this.open = { host, topic };
    this.#showSoon(host, topic);
  }

  show(host: HTMLElement, topic: Topic): void {
    this.#cancel();
    this.close();
    const open = { host, topic };
    this.open = open;
    this.isShown = true;
    topic.example?.().then(
      (example) => {
        if (this.open === open) this.example = example;
      },
      (error: unknown) => {
        // The words still explain the term.
        console.error(error);
      },
    );
  }

  /** The pointer is on the surface, or back on the term. */
  keep(): void {
    clearTimeout(this.#closing);
  }

  /**
   * The pointer left a term, or the surface.
   *
   * @param host - The term. The explanation of another one, which has the focus, stays open.
   */
  leave(host?: HTMLElement): void {
    if (host === undefined || this.#next?.host === host) this.#cancel();
    if (host !== undefined && !this.isOf(host)) return;
    this.keep();
    this.#closing = setTimeout(() => {
      this.close();
    }, LEAVE_DELAY);
  }

  /** Closes the explanation. Another term that waits for its own keeps its time. */
  close(): void {
    this.keep();
    this.open = undefined;
    this.isShown = false;
    this.example = undefined;
  }

  /** The element is used in another way or is gone, so it needs no explanation now or soon. */
  drop(host: HTMLElement): void {
    if (this.#next?.host === host) this.#cancel();
    if (this.isOf(host)) this.close();
  }

  #showSoon(host: HTMLElement, topic: Topic): void {
    this.#cancel();
    const timer = setTimeout(() => {
      this.show(host, topic);
    }, HOVER_DELAY);
    this.#next = { host, timer };
  }

  #cancel(): void {
    clearTimeout(this.#next?.timer);
    this.#next = undefined;
  }
}

export const explainer = new Explainer();

/**
 * Explains the term in an element, for the pointer and for the keyboard.
 *
 * @param topic - Explanation of the term. An element without one stays as it is.
 * @param opens - A press opens the explanation at once. Without it, a press has another use there.
 */
export function explained(topic: Topic | undefined, opens: boolean): Attachment<HTMLElement> | undefined {
  if (!topic) return undefined;
  return (term) => {
    const host = term.closest<HTMLElement>("[tabindex], button") ?? term;
    const listeners = new AbortController();
    const { signal } = listeners;
    /** The explanation was open when the press began, so the press only closes it. */
    let wasShown = false;

    const onenter = ({ pointerType }: PointerEvent): void => {
      if (pointerType !== "touch") explainer.enter(host, topic);
    };
    const onleave = (): void => {
      explainer.leave(host);
    };
    const onpress = (): void => {
      wasShown = explainer.isOf(host) && explainer.isShown;
      explainer.drop(host);
    };
    const onclick = (): void => {
      if (opens && !wasShown) explainer.show(host, topic);
      wasShown = false;
    };
    const onfocus = (): void => {
      if (host.matches(":focus-visible")) explainer.focus(host, topic);
    };
    const onkeydown = ({ key }: KeyboardEvent): void => {
      if (USED_KEYS.has(key)) explainer.drop(host);
    };
    const onblur = (): void => {
      explainer.drop(host);
    };
    term.addEventListener("pointerenter", onenter, { signal });
    term.addEventListener("pointerleave", onleave, { signal });
    host.addEventListener("pointerdown", onpress, { signal });
    host.addEventListener("click", onclick, { signal });
    host.addEventListener("keydown", onkeydown, { signal });
    host.addEventListener("focus", onfocus, { signal });
    host.addEventListener("blur", onblur, { signal });
    return () => {
      listeners.abort();
      explainer.drop(host);
    };
  };
}
