import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { parse } from "svelte/compiler";

/** One broken rule, with its place. */
export interface Problem {
  file: string;
  line: number;
  message: string;
}

/** The only files that may hold color values. */
const COLOR_FILES = new Set(["apps/client/src/lib/styles/tokens.css", "crates/fg-data/src/viewer_style.css"]);

/** Development pages are not part of a release, so their texts are not translated. */
const DEVELOPMENT_PAGES = "apps/client/src/dev/";

/** Attributes that a person can read or hear. */
const TEXT_ATTRIBUTES = new Set([
  "alt",
  "aria-description",
  "aria-label",
  "aria-placeholder",
  "aria-roledescription",
  "aria-valuetext",
  "label",
  "placeholder",
  "title",
]);

const COLOR = /#(?:[0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{3,4})\b|\b(?:rgba?|hsla?|oklch|oklab)\(/giu;
const NATIVE_DIALOG =
  /\b(?:window|globalThis)\s*\.\s*(?:confirm|alert|prompt)\b|(?<![.\w])(?:confirm|alert)\(/gu;
const LETTER = /\p{L}/u;

/** Returns the 1-based line of a character position. */
function lineAt(source: string, position: number): number {
  return source.slice(0, position).split("\n").length;
}

function matches(file: string, source: string, pattern: RegExp, message: string): Problem[] {
  return [...source.matchAll(pattern)].map((match) => ({
    file,
    line: lineAt(source, match.index),
    message: `${message}: ${match[0]}`,
  }));
}

/** Any node of the Svelte syntax tree. Only the fields that the checks read are described. */
interface SyntaxNode {
  type: string;
  start: number;
  name?: string;
  data?: string;
}

function isSyntaxNode(value: unknown): value is SyntaxNode {
  return (
    typeof value === "object" &&
    value !== null &&
    "type" in value &&
    typeof value.type === "string" &&
    "start" in value &&
    typeof value.start === "number"
  );
}

function visit(value: unknown, onNode: (node: SyntaxNode) => boolean): void {
  if (Array.isArray(value)) {
    for (const item of value) visit(item, onNode);
    return;
  }
  if (typeof value !== "object" || value === null) return;
  if (isSyntaxNode(value) && !onNode(value)) return;
  for (const child of Object.values(value)) visit(child, onNode);
}

function hasLiteralText(attribute: SyntaxNode): boolean {
  let found = false;
  visit(Object.values(attribute), (node) => {
    if (node.type === "Text" && LETTER.test(node.data ?? "")) found = true;
    return true;
  });
  return found;
}

/** Finds native selects and texts that are not in the catalogs. */
export function checkTemplate(file: string, source: string): Problem[] {
  const problems: Problem[] = [];
  const add = (node: SyntaxNode, message: string): void => {
    problems.push({ file, line: lineAt(source, node.start), message });
  };
  visit(parse(source, { modern: true }).fragment, (node) => {
    if (node.type === "RegularElement" && node.name === "select") add(node, "native select");
    if (node.type === "Text" && LETTER.test(node.data ?? "")) {
      add(node, `text outside the catalogs: ${(node.data ?? "").trim()}`);
    }
    if (node.type !== "Attribute") return true;
    if (TEXT_ATTRIBUTES.has(node.name ?? "") && hasLiteralText(node)) {
      add(node, `text outside the catalogs in "${node.name ?? ""}"`);
    }
    return false;
  });
  return problems;
}

/** Applies every rule that fits a file. */
export function checkFile(file: string, source: string): Problem[] {
  const problems: Problem[] = [];
  if (!COLOR_FILES.has(file)) problems.push(...matches(file, source, COLOR, "color outside the token file"));
  if (/\.(?:svelte|ts)$/u.test(file)) problems.push(...matches(file, source, NATIVE_DIALOG, "native dialog"));
  if (file.endsWith(".svelte") && !file.startsWith(DEVELOPMENT_PAGES)) {
    problems.push(...checkTemplate(file, source));
  }
  return problems;
}

function trackedFiles(): string[] {
  const output = execFileSync(
    "git",
    ["ls-files", "--cached", "--others", "--exclude-standard", "apps/client/src", "crates"],
    { encoding: "utf8" },
  );
  return output
    .split("\n")
    .filter((file) => /\.(?:svelte|ts|css|rs)$/u.test(file) && !/fixtures\/|tests?\//u.test(file));
}

if (import.meta.main) {
  const problems = trackedFiles().flatMap((file) => checkFile(file, readFileSync(file, "utf8")));
  for (const { file, line, message } of problems) console.error(`${file}:${String(line)} ${message}`);
  if (problems.length > 0) process.exitCode = 1;
  else console.log("Repository rules: no problem");
}
