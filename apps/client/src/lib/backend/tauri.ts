import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type Backend, pageAddress } from "./backend";
import { readError } from "./errors";
import { nothing, type Schema } from "./schema";
import { ANSWERS } from "./types";

/** Must match `PROTOCOL` in `src-tauri/src/filing_pages.rs` and `frame-src` in `tauri.conf.json`. */
const PROTOCOL = "filing";

async function ask<T>(
  command: string,
  schema: Schema<T>,
  input?: Readonly<Record<string, unknown>>,
): Promise<T> {
  let answer: unknown;
  try {
    answer = await invoke<unknown>(command, input);
  } catch (thrown) {
    throw readError(thrown);
  }
  return schema(answer, command);
}

/** The core inside the desktop app. */
export const tauriBackend: Backend = {
  refreshList: () => ask("refresh_list", ANSWERS.refresh_list),
  followCompanies: (onchange) => {
    const channel = new Channel<unknown>((companies) => {
      onchange(ANSWERS.companies(companies, "companies"));
    });
    return ask("follow_companies", nothing, { channel });
  },
  startDownload: (company) => ask("start_download", nothing, { company }),
  cancelDownload: (company) => ask("cancel_download", nothing, { company }),
  removeCompany: (company) => ask("remove_company", nothing, { company }),
  recentCompanies: () => ask("recent_companies", ANSWERS.recent_companies),
  companyOpened: (company) => ask("company_opened", nothing, { company }),
  summary: (company) => ask("summary", ANSWERS.summary, { company }),
  statement: (company, statement, periods) =>
    ask("statement", ANSWERS.statement, { company, statement, periods }),
  ratios: (company, periods) => ask("ratios", ANSWERS.ratios, { company, periods }),
  valuation: (company, periods) => ask("valuation", ANSWERS.valuation, { company, periods }),
  figure: (company, { year, span, measure }) =>
    ask("figure", ANSWERS.figure, { company, year, span, measure }),
  figureNow: (company, measure) => ask("figure_now", ANSWERS.figure_now, { company, measure }),
  figures: (company, keys) => ask("figures", ANSWERS.figures, { company, keys }),
  figuresNow: (company, measures) => ask("figures_now", ANSWERS.figures_now, { company, measures }),
  worth: (company) => ask("worth", ANSWERS.worth, { company }),
  forecast: (company) => ask("forecast", ANSWERS.forecast, { company }),
  forecastFigure: (company, quarter, day) =>
    ask("forecast_figure", ANSWERS.forecast_figure, { company, quarter, day }),
  revenueOn: (company, quarter, day) => ask("revenue_on", ANSWERS.revenue_on, { company, quarter, day }),
  outlookFigures: (company) => ask("outlook_figures", ANSWERS.outlook_figures, { company }),
  typePrices: (company, day, values) => ask("type_prices", ANSWERS.worth, { company, day, values }),
  removeTypedPrices: (company) => ask("remove_typed_prices", ANSWERS.worth, { company }),
  filings: (company) => ask("filings", ANSWERS.filings, { company }),
  reportedStatement: (company, statement, accession) =>
    ask("reported_statement", ANSWERS.reported_statement, { company, statement, accession }),
  pageSections: (company, accession, document) =>
    ask("page_sections", ANSWERS.page_sections, { company, accession, document }),
  preferences: () => ask("preferences", ANSWERS.preferences),
  about: () => ask("about", ANSWERS.about),
  saveSetting: (setting) => ask("save_setting", nothing, { setting }),
  showWindow: () => ask("show_window", nothing),
  window: {
    minimize: () => getCurrentWindow().minimize(),
    toggleMaximize: () => getCurrentWindow().toggleMaximize(),
    isMaximized: () => getCurrentWindow().isMaximized(),
    close: () => getCurrentWindow().close(),
  },
  openAddress: (address) => ask("open_address", nothing, { address }),
  saveExport: ({ workbook, format, name, title }) =>
    ask("save_export", ANSWERS.save_export, { workbook, format, name, title }),
  openExportFolder: () => ask("open_export_folder", nothing),
  // Linux uses `filing://localhost/` and Windows `http://filing.localhost/`.
  pageAddress: async (company, place, language) => {
    const { accession, document, anchor } = place;
    const { part, lost } = await ask("page_part", ANSWERS.page_part, {
      company,
      accession,
      document,
      anchor,
    });
    return { address: pageAddress(convertFileSrc("", PROTOCOL), company, place, { part, language }), lost };
  },
};
