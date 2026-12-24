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
  areas: {
    label: "Áreas",
    companies: "Empresas",
    compare: "Comparar",
    planned: "Previsto",
    portfolios: "Portafolios",
    market: "Mercado",
    projects: "Proyectos",
    economy: "Economía",
    retirement: "Retiro",
    chat: "Chat",
    plugins: "Complementos",
    settings: "Configuración",
    inProgress: "En desarrollo",
    menu: "Menú",
  },
  companies: {
    label: "Empresas en este dispositivo",
    none: "No hay empresas en este dispositivo.",
  },
  statements: {
    label: "Estado financiero",
    filing: "Informe",
    income: "Estado de resultados",
    balance: "Estado de situación financiera",
    cash_flow: "Flujos de efectivo",
    none: "Esta empresa no tiene informes en este dispositivo.",
  },
  source: {
    label: "Fuente",
    close: "Cerrar",
    back: "Volver a la tabla",
    resize: "Ancho de la fuente",
    open: "Abrir en la SEC",
    filed: (form, date) => `${form}, presentado el ${date}`,
    places: {
      matched:
        "Este informe no marca sus números. La aplicación encontró este por su línea, periodo y valor.",
      later: "El informe original no marca este número. Este es un informe posterior con el mismo número.",
      statement: "No se conoce el lugar exacto del número. Este es el documento que lo tiene.",
    },
  },
  settings: {
    theme: "Tema",
    themes: { system: "Sistema", light: "Claro", dark: "Oscuro" },
    language: "Idioma",
    languages: { en: "English", es: "Español" },
    keyboard: "Teclado",
    showKeys: "Lista de teclas",
    notKept: "Tus preferencias no se pueden guardar. Funcionan hasta que cierres la aplicación.",
  },
  keys: {
    title: "Teclas",
    close: "Cerrar",
    move: "Moverse en una tabla",
    check: "Revisar un número",
    choose: "Elegir varias celdas",
    copy: "Copiar las celdas elegidas",
    escape: "Cerrar la capa superior y después la fuente",
    back: "Volver",
    list: "Lista de teclas",
    names: {
      arrows: "Flechas",
      enter: "Intro",
      shift: "Mayús",
      control: "Ctrl",
      alt: "Alt",
      left: "Izquierda",
      escape: "Esc",
    },
  },
  problems: {
    data: "No se pueden leer los datos de este dispositivo.",
    address: "El navegador no se abrió.",
    retry: "Intentar de nuevo",
  },
  preparing: "Preparando la tabla",
};
