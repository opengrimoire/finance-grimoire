/** Functions that run in the page of the app. Each one is sent alone, as text. */

/** What a person looks for: a kind of element, its name, and the row or the place that it is in. */
export interface Wanted {
  role: string;
  /** A regular expression for the whole name. Without it, the first element of the kind is right. */
  name?: string;
  /** A regular expression for the first cell of the row. */
  row?: string;
}

/** Finds the first visible element with this role and name, as a screen reader sees them. */
export function find({ role, name, row }: Wanted): Element | null {
  const own: Record<string, string> = {
    button: "button:not([role])",
    // Every table with numbers has the role grid, so its plain cells have these roles.
    gridcell: "[role=grid] td",
    rowheader: "[role=grid] th[scope=row]",
    complementary: "aside",
    table: "table:not([role])",
    heading: "h1, h2, h3",
    list: "ol, ul, dl",
    link: "a[href]:not([role])",
    searchbox: "input[type=search]",
    textbox: "input[type=text], input:not([type])",
  };
  const clean = (text: string | null | undefined): string => (text ?? "").replaceAll(/\s+/gu, " ").trim();
  const named = (element: Element): string => {
    const by = element.getAttribute("aria-labelledby")?.split(" ") ?? [];
    if (by.length > 0) return clean(by.map((id) => document.getElementById(id)?.textContent).join(" "));
    return clean(element.getAttribute("aria-label") ?? element.textContent);
  };
  const fits = (pattern: string, text: string): boolean => new RegExp(`^(?:${pattern})$`, "u").test(text);
  const selector = [`[role=${role}]`, own[role]].filter((part) => part !== undefined).join(", ");
  for (const element of document.querySelectorAll(selector)) {
    if (element.getClientRects().length === 0) continue;
    if (name !== undefined && !fits(name, named(element))) continue;
    if (row !== undefined) {
      const first = element.closest("tr, [role=row]")?.querySelector("th, [role=rowheader], [role=cell]");
      if (!first || !fits(row, clean(first.textContent))) continue;
    }
    return element;
  }
  return null;
}

/** Returns the text that a person sees in the page. */
export function readText(): string {
  return document.body.innerText;
}

/** Returns what the filing marks. */
export function readMark(): string | null {
  return document.querySelector(":target")?.textContent.trim() ?? null;
}

/**
 * Names the next key on the way from the focus to an element, or nothing when the focus is there.
 *
 * The arrows move inside a group, such as a table or a list. Everywhere else, only Tab moves.
 */
export function nextKey(
  target: Element,
): "Tab" | "ArrowDown" | "ArrowUp" | "ArrowLeft" | "ArrowRight" | null {
  const focus = document.activeElement;
  if (focus === target || focus === null) return focus === null ? "Tab" : null;
  const group = focus.closest("[role=grid], [role=tablist], [role=radiogroup], [role=menu]");
  if (!group?.contains(target)) return "Tab";
  if (group.getAttribute("role") === "grid") {
    const from = focus.closest<HTMLTableCellElement>("td, th");
    const to = target.closest<HTMLTableCellElement>("td, th");
    if (!from || !to) return "Tab";
    const rows = [...group.querySelectorAll("tr")];
    const place = (cell: HTMLElement): number => rows.findIndex((row) => row.contains(cell));
    const down = place(to) - place(from);
    if (down !== 0) return down > 0 ? "ArrowDown" : "ArrowUp";
    return to.cellIndex > from.cellIndex ? "ArrowRight" : "ArrowLeft";
  }
  const isMenu = group.getAttribute("role") === "menu";
  const isLater = (focus.compareDocumentPosition(target) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
  if (isMenu) return isLater ? "ArrowDown" : "ArrowUp";
  return isLater ? "ArrowRight" : "ArrowLeft";
}

/** Names the next key on the way to an option of an open list, whose field keeps the focus. */
export function nextOptionKey(option: Element): "ArrowDown" | "ArrowUp" | null {
  const id = document.activeElement?.getAttribute("aria-activedescendant");
  if (id === option.id) return null;
  const active = document.getElementById(id ?? "");
  if (active === null) return "ArrowDown";
  const isLater = (active.compareDocumentPosition(option) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
  return isLater ? "ArrowDown" : "ArrowUp";
}

/** Doubles the size of the text, as the settings of a system can do. */
export function enlarge(): void {
  document.documentElement.style.fontSize = "200%";
}

/** Describes the element with the focus, for the message of a failed step. */
export function describeFocus(): string {
  const focus = document.activeElement;
  const name = focus?.getAttribute("aria-label") ?? focus?.textContent.trim().slice(0, 60) ?? "";
  return `${focus?.tagName.toLowerCase() ?? "nothing"} "${name}"${document.hasFocus() ? "" : ", in a window without the focus"}`;
}

/** The way of the page to the core. */
interface Core {
  invoke: (command: string) => Promise<unknown>;
}

/** Asks the core for the choices that it stored. The page shows a choice before the core has it. */
export function storedChoices(): Promise<unknown> {
  const page = window as unknown as { __TAURI_INTERNALS__: Core };
  return page.__TAURI_INTERNALS__.invoke("preferences");
}
