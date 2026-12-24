import type { Texts } from "./en";

/** Every text of the interface in Spanish, for a reader in Mexico. */
export const es: Texts = {
  currencies: { USD: "dólares estadounidenses" },
  units: {
    table: (scale, currency, has) => {
      const many = { 0: "", 3: "Miles de ", 6: "Millones de ", 9: "Miles de millones de " }[scale] ?? "";
      const what = currency + (has.shares ? " y de acciones" : "");
      const line = many + what + (has.perShare ? ", excepto datos por acción" : "");
      return line.charAt(0).toUpperCase() + line.slice(1);
    },
    perShare: (currency) => `${currency} por acción`,
    shares: "acciones",
    days: "días",
    times: "veces",
  },
  large: { 6: "millones", 9: "mil millones", 12: "billones" },
  periods: {
    quarter: "Trimestre terminado el",
    half: "6 meses terminados el",
    nineMonths: "9 meses terminados el",
    year: "Año terminado el",
    other: "Periodo terminado el",
    moment: "Al",
  },
  states: {
    meaningless: "n/s",
    notApplicable: "n/a",
  },
  columnPeriods: {
    quarter: "Trimestre",
    half: "6 meses",
    nineMonths: "9 meses",
    year: "Año",
    other: "Periodo",
    moment: "Al",
  },
  spokenStates: {
    missing: "Sin dato",
    meaningless: "Sin significado",
    not_applicable: "No aplica",
  },
  reasons: {
    not_reported: "El documento no tiene un número para esta línea y este periodo.",
    incomplete: "Solo algunos de los periodos que este resultado necesita tienen el número.",
    basis_changed:
      "La empresa reexpresó sus cifras entre los documentos que necesita este resultado, así que no se pueden combinar.",
    not_derivable: "Este número no se suma en el tiempo y ningún documento lo da para este periodo.",
    negative_base: "El divisor es negativo o casi cero, así que el resultado no tiene significado.",
    no_such_item: "La empresa no tiene este tipo de partida.",
  },
  areas: {
    label: "Áreas",
    companies: "Empresas",
    compare: "Comparar",
    planned: "Planeado",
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
    label: "Empresas",
    none: "No hay empresas en este dispositivo.",
    download: (size) => `Descargar, ${size}`,
    update: (size) => `Actualizar, ${size}`,
    waiting: "En espera",
    progress: (done, size) => `${done} de ${size}`,
    cancel: "Cancelar",
    actionOf: (action, company) => `${action}, ${company}`,
    problems: {
      connection: "Se perdió la conexión. Otro intento continúa desde donde se detuvo.",
      server: "El servidor no entrega los archivos en este momento. Lo que ya llegó se conserva.",
      signature: "Un archivo no es el que promete la lista de datos, así que la aplicación lo rechazó.",
      content: "La aplicación no puede leer los archivos de esta empresa.",
    },
  },
  list: {
    no_source: "Esta versión de la aplicación no puede descargar datos.",
    other_app: "La aplicación está abierta dos veces. Solo la primera puede recibir datos nuevos.",
    connection: "La aplicación necesita internet una vez, para recibir la lista de empresas.",
    server: "El servidor no entrega la lista de empresas en este momento.",
    expired: (day) =>
      `${day === undefined ? "La lista de datos del servidor está vencida." : `La lista de datos está vencida desde el ${day}.`} Pueden faltar datos nuevos. Los datos de este dispositivo funcionan.`,
    older:
      "El servidor tiene una lista de datos más antigua que este dispositivo. La aplicación conserva la más nueva.",
    signature:
      "La nueva lista de datos no tiene una firma válida, así que la aplicación la rechazó. Los datos de este dispositivo funcionan.",
    revoked:
      "La clave que firmó esta lista de datos fue reemplazada. La aplicación necesita una lista nueva para descargar datos.",
    newer_app:
      "Los datos nuevos necesitan una versión más reciente de la aplicación. Los datos de este dispositivo funcionan.",
    content: "La aplicación no puede leer la nueva lista de datos. Los datos de este dispositivo funcionan.",
    disk: "La aplicación no puede guardar datos en este dispositivo.",
    space: "Este dispositivo no tiene suficiente espacio libre.",
  },
  statements: {
    label: "Estado financiero",
    filing: "Reporte",
    income: "Estado de resultados",
    balance: "Estado de situación financiera",
    cash_flow: "Flujos de efectivo",
    none: "Esta empresa no tiene reportes en este dispositivo.",
    notInFiling: "Este reporte no tiene este estado financiero.",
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
        "Este reporte no marca sus números. La aplicación encontró este número por su línea, periodo y valor.",
      later: "El reporte original no marca este número. Este es un reporte posterior con el mismo número.",
      statement: "No se conoce el lugar exacto del número. Este es el documento que lo tiene.",
    },
  },
  settings: {
    theme: "Tema",
    themes: { system: "Sistema", light: "Claro", dark: "Oscuro" },
    language: "Idioma",
    languages: { en: "English", es: "Español" },
    keyboard: "Teclado",
    showKeys: "Atajos de teclado",
    notKept: "Tus preferencias no se pueden guardar. Funcionan hasta que cierres la aplicación.",
  },
  keys: {
    title: "Atajos de teclado",
    close: "Cerrar",
    move: "Moverse en una tabla",
    check: "Revisar un número",
    choose: "Elegir varias celdas",
    copy: "Copiar las celdas elegidas",
    escape: "Cerrar el menú o el panel del documento",
    back: "Volver",
    list: "Atajos de teclado",
    names: {
      arrows: "Flechas",
      enter: "Enter",
      shift: "Shift",
      control: "Ctrl",
      alt: "Alt",
      left: "Izquierda",
      escape: "Esc",
    },
  },
  problems: {
    data: "No se pueden leer los datos de este dispositivo.",
    address: "El navegador no se abrió.",
    page: "No se puede leer esta página en este dispositivo. El enlace de abajo abre el original.",
    retry: "Intentar de nuevo",
  },
  preparing: "Preparando la tabla",
};
