import type { Texts } from "./en";

/** Every text of the interface in Spanish, for a reader in Mexico. */
export const es: Texts = {
  currencies: { USD: "dólares estadounidenses" },
  units: {
    table: (scale, currency, has) => {
      const many = { 0: "", 3: "Miles de ", 6: "Millones de ", 9: "Miles de millones de " }[scale] ?? "";
      const what = currency + (has.shares ? " y de acciones" : "");
      const line = many + what + (has.perShare ? ", excepto por acción" : "");
      return line.charAt(0).toUpperCase() + line.slice(1);
    },
    perShare: (currency) => `${currency} por acción`,
    shares: "acciones",
    days: "días",
    times: "veces",
  },
  large: { 6: "millones", 9: "mil millones", 12: "billones" },
  periods: {
    quarter: "Trimestre al",
    half: "6 meses al",
    nineMonths: "9 meses al",
    year: "Año al",
    other: "Periodo al",
    moment: "Al",
  },
  states: {
    meaningless: "n/s",
    notApplicable: "n/a",
  },
  spokenStates: {
    missing: "Sin dato",
    meaningless: "Sin significado",
    not_applicable: "No aplica",
  },
  reasons: {
    not_reported: "El documento no tiene un número para esta línea y este periodo.",
    negative_base:
      "El número de abajo de la división es negativo o casi cero, así que el resultado no tiene significado.",
    no_such_item: "La empresa no tiene este tipo de partida.",
  },
};
