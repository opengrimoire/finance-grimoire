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
