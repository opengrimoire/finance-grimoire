/** Two ways to use the app: with the pointer, and with the keyboard alone. */
import { type Wanted, find, nextKey, nextOptionKey } from "./page.ts";
import { type Key, type Reference, type Session, until } from "./webdriver.ts";

/** More keys than the longest way in the app. A person would stop long before. */
const MOST_KEYS = 300;

/** Fields take the text when the focus is there, and an arrow chooses in a group of radio buttons. */
const CHOSEN_BY_FOCUS: ReadonlySet<string> = new Set(["radio", "searchbox", "textbox"]);

export type HandKind = "pointer" | "keyboard";

/** Uses the app as one person does. */
export class Hand {
  readonly session: Session;
  readonly kind: HandKind;

  constructor(session: Session, kind: HandKind) {
    this.session = session;
    this.kind = kind;
  }

  /** Waits for an element. */
  async see(wanted: Wanted): Promise<Reference> {
    return until(describe(wanted), () => this.session.element(find, wanted));
  }

  /** Waits until an element is gone. */
  async miss(wanted: Wanted): Promise<void> {
    await until(`no ${describe(wanted)}`, async () => (await this.session.element(find, wanted)) === null);
  }

  /** Goes to an element and uses it. */
  async use(wanted: Wanted): Promise<void> {
    const element = await this.see(wanted);
    if (this.kind === "pointer") {
      await this.session.click(element);
      return;
    }
    await this.#reach(wanted);
    if (!CHOSEN_BY_FOCUS.has(wanted.role)) await this.session.press("Enter");
  }

  /** Writes into a field. */
  async write(wanted: Wanted, text: string): Promise<void> {
    await this.use(wanted);
    await this.session.type(text);
  }

  /** Opens a list and chooses options in it. A list for several options stays open until Escape. */
  async choose(list: Wanted, ...options: readonly string[]): Promise<void> {
    await this.use(list);
    for (const name of options) {
      const option: Wanted = { role: "option", name };
      const element = await this.see(option);
      if (this.kind === "pointer") {
        await this.session.click(element);
        continue;
      }
      await this.#press(option, () => this.session.run(nextOptionKey, element));
      await this.session.press("Enter");
    }
  }

  /** Moves the focus to an element, with the keys that a person would press. */
  async #reach(wanted: Wanted): Promise<void> {
    // The page can draw the element again on the way.
    await this.#press(wanted, async () => this.session.run(nextKey, await this.see(wanted)));
  }

  /** Presses the keys of a way until it ends. */
  async #press(wanted: Wanted, next: () => Promise<Key | null>): Promise<void> {
    for (let keys = 0; keys <= MOST_KEYS; keys += 1) {
      const key = await next();
      if (key === null) return;
      await this.session.press(key);
    }
    throw new Error(`The keyboard never gets to ${describe(wanted)}`);
  }
}

function describe({ role, name = "any name", row }: Wanted): string {
  return `${role} "${name}"${row === undefined ? "" : ` in the row "${row}"`}`;
}
