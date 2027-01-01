/** The few commands of the WebDriver standard that the test of the whole app needs. */

/** The name that the standard gives to a reference to an element. */
const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";
/** Time for one state to appear. A slow machine without a graphics card needs seconds, not a minute. */
const PATIENCE_MS = 60_000;
const PAUSE_MS = 50;

/** Keys by the code that the standard gives to them. */
export const KEYS = {
  Alt: "\uE00A",
  ArrowDown: "\uE015",
  ArrowLeft: "\uE012",
  ArrowRight: "\uE014",
  ArrowUp: "\uE013",
  Backspace: "\uE003",
  Control: "\uE009",
  Enter: "\uE007",
  Escape: "\uE00C",
  Tab: "\uE004",
} as const;
export type Key = keyof typeof KEYS;

/** A value that can go to the page and back. */
type Json = string | number | boolean | null | readonly Json[] | { readonly [name: string]: Json };
/** Stands for an element of the page. */
export type Reference = Readonly<Record<typeof ELEMENT, string>>;
/** The values that go to a function of the page, where each reference becomes its element. */
type Sent<Values extends readonly unknown[]> = {
  [Place in keyof Values]: Values[Place] extends Element ? Reference : Values[Place];
};

/** Waits until the check returns something, and says what was missing when it never does. */
export async function until<T>(what: string, check: () => Promise<T | null | false | undefined>): Promise<T> {
  const end = performance.now() + PATIENCE_MS;
  let last: unknown;
  while (performance.now() < end) {
    try {
      const found = await check();
      if (found !== null && found !== undefined && found !== false) return found;
      last = undefined;
    } catch (error) {
      // The page can change between two commands, so the next try decides.
      last = error;
    }
    await new Promise((resolve) => setTimeout(resolve, PAUSE_MS));
  }
  throw new Error(`Never seen: ${what}`, { cause: last });
}

/** Scrolls as a person does, until an element is well inside its area. */
function showWhole(element: Element): void {
  element.scrollIntoView({ block: "center", inline: "center" });
}

/** One open app. */
export class Session {
  readonly #address: string;

  private constructor(address: string) {
    this.#address = address;
  }

  /** Starts the app through a driver that runs already. */
  static async open(driver: string, capabilities: Json): Promise<Session> {
    const answer = await command(driver, "POST", "/session", { capabilities: { alwaysMatch: capabilities } });
    if (!isRecord(answer) || typeof answer["sessionId"] !== "string") throw new Error("No session");
    return new Session(`${driver}/session/${answer["sessionId"]}`);
  }

  /** Closes the app. */
  async close(): Promise<void> {
    await this.#send("DELETE", "");
  }

  /** Runs a function in the page. It is sent as text, so it can use nothing from outside. */
  async run<Arguments extends readonly unknown[], Answer>(
    work: (...values: Arguments) => Answer,
    ...values: Sent<Arguments>
  ): Promise<Answer> {
    const script = `return (${work.toString()})(...arguments)`;
    return (await this.#send("POST", "/execute/sync", { script, args: values })) as Answer;
  }

  /**
   * Runs a function in the page and waits for what its promise gives. It is sent as text, so it can use nothing
   * from outside.
   */
  async wait<Arguments extends readonly unknown[], Answer>(
    work: (...values: Arguments) => Promise<Answer>,
    ...values: Sent<Arguments>
  ): Promise<Answer> {
    // The driver adds one last value, the function that ends the script.
    const script = `const values = Array.from(arguments); const end = values.pop(); (${work.toString()})(...values).then((answer) => end({ answer }), (error) => end({ failure: String(error) }));`;
    const result = await this.#send("POST", "/execute/async", { script, args: values });
    if (!isRecord(result)) throw new Error("The page gave no answer.");
    if ("failure" in result) throw new Error(`The page failed: ${String(result["failure"])}`);
    return result["answer"] as Answer;
  }

  /** Finds an element with a function that runs in the page. */
  async element<Arguments extends readonly unknown[]>(
    work: (...values: Arguments) => unknown,
    ...values: Sent<Arguments>
  ): Promise<Reference | null> {
    const found: unknown = await this.run(work, ...values);
    return isRecord(found) && typeof found[ELEMENT] === "string" ? { [ELEMENT]: found[ELEMENT] } : null;
  }

  /** Clicks with the pointer in the middle of an element. */
  async click(element: Reference): Promise<void> {
    // The driver stops when the element touches the edge, where a scroll bar can cover it.
    await this.run(showWhole, element);
    await this.#send("POST", `/element/${element[ELEMENT]}/click`, {});
  }

  /** Presses keys together, such as Control and a letter. */
  async press(...keys: readonly (Key | (string & {}))[]): Promise<void> {
    const values = keys.map((key) => (key in KEYS ? KEYS[key as Key] : key));
    const down = values.map((value) => ({ type: "keyDown", value }));
    const up = values.toReversed().map((value) => ({ type: "keyUp", value }));
    await this.#send("POST", "/actions", {
      actions: [{ type: "key", id: "keyboard", actions: [...down, ...up] }],
    });
  }

  /** Writes text with the keyboard into the element with the focus. */
  async type(text: string): Promise<void> {
    for (const letter of text) await this.press(letter);
  }

  /** Runs a function in the document of a frame, and comes back to the page. */
  async inFrame<Answer>(frame: Reference, work: () => Answer): Promise<Answer> {
    await this.#send("POST", "/frame", { id: frame });
    try {
      return await this.run(work);
    } finally {
      await this.#send("POST", "/frame", { id: null });
      // WebKit leaves the keyboard with the frame.
      await this.run(() => {
        window.focus();
      });
    }
  }

  /** Returns a picture of the window as a PNG file. */
  async picture(): Promise<Buffer> {
    const picture = await this.#send("GET", "/screenshot");
    if (typeof picture !== "string") throw new Error("No picture");
    return Buffer.from(picture, "base64");
  }

  async #send(method: string, path: string, body?: unknown): Promise<unknown> {
    return command(this.#address, method, path, body);
  }
}

/** Sends one command to a driver. */
export async function command(
  address: string,
  method: string,
  path: string,
  body?: unknown,
): Promise<unknown> {
  const response = await fetch(address + path, {
    method,
    ...(body === undefined
      ? {}
      : { body: JSON.stringify(body), headers: { "content-type": "application/json" } }),
  });
  const answer: unknown = await response.json();
  const value = isRecord(answer) ? answer["value"] : undefined;
  if (response.ok) return value;
  const message = isRecord(value) ? `${String(value["error"])}: ${String(value["message"])}` : "";
  throw new Error(`${method} ${path}: ${message}`);
}

/** Tells whether a value of unknown shape has names and values. */
export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}
