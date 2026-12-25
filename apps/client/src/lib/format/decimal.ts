/** A decimal number as text, for example `-12.50`. The core sends numbers this way, so none is rounded. */
export type Decimal = string;

/** Multiplies a number by a power of ten without rounding it. */
export function shift(value: Decimal, power: number): Decimal {
  const [, sign = "", whole = "0", part = ""] = /^(-?)(\d+)(?:\.(\d+))?$/u.exec(value) ?? [];
  const digits = whole + part;
  const point = whole.length + power;
  const padded = point <= 0 ? "0".repeat(1 - point) + digits : digits.padEnd(point, "0");
  const at = Math.max(point, 1);
  const left = padded.slice(0, at).replace(/^0+(?=\d)/u, "");
  const right = padded.slice(at).replace(/0+$/u, "");
  return sign + left + (right === "" ? "" : `.${right}`);
}

/** Tells whether a number is zero. */
export function isZero(value: Decimal): boolean {
  return !/[1-9]/u.test(value);
}

/** Returns how many digits a number has before its decimal point, without zeros at the start. */
export function wholeDigits(value: Decimal): number {
  return /^-?0*(\d*)/u.exec(value)?.[1]?.length ?? 0;
}

/** Digits that a number has after its point in a division. */
const PARTS = 28;

/** Writes a number as a count of its smallest part, for whole numbers of any size. */
function toParts(value: Decimal): bigint {
  const [whole = "0", part = ""] = value.replace("-", "").split(".");
  const parts = BigInt(whole + part.padEnd(PARTS, "0").slice(0, PARTS));
  return value.startsWith("-") ? -parts : parts;
}

/**
 * Returns a number as an index in which another one is 100, with a fixed count of decimals.
 *
 * @param base - The number that counts as 100. It is above zero.
 */
export function indexOf(value: Decimal, base: Decimal, decimals: number): Decimal {
  const divisor = toParts(base);
  if (divisor <= 0n) throw new RangeError(`An index cannot start at ${base}`);
  const parts = toParts(value) * 100n * 10n ** BigInt(decimals);
  const half = parts < 0n ? -divisor : divisor;
  // Twice the number plus the divisor rounds the last digit away from zero.
  const rounded = (2n * parts + half) / (2n * divisor);
  return shift(rounded.toString(), -decimals);
}
