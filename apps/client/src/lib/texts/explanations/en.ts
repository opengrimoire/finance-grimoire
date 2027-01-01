/** What a beginner needs to know about a term. It never says that a value is good or bad, or what to do. */
export interface Explanation {
  /** What it is, in one sentence. */
  readonly what: string;
  /** What can mislead, in one sentence. */
  readonly beware: string;
}

/**
 * Explains the terms of the app in our own words. `docs/measures.md` names the sources of the definitions.
 * Each name is the one of the measure, the ratio, the method or the word.
 */
export const explanations = {
  measures: {
    revenue: {
      what: "What the company earned from its goods and services, before any cost is taken away.",
      beware: "It counts when the company delivers, so the customer can pay earlier or later.",
    },
    cost_of_revenue: {
      what: "The direct cost of the goods and services that the company sold.",
      beware: "Companies decide what belongs here, and some show depreciation in another line.",
    },
    gross_profit: {
      what: "What is left of the revenue after the cost of revenue.",
      beware: "Two companies are only comparable here if they put the same costs in the cost of revenue.",
    },
    research_and_development: {
      what: "What the company spent to find new knowledge and to create or improve products.",
      beware: "Most of it counts as a cost at once, even if the products bring revenue years later.",
    },
    selling_general_and_administrative: {
      what: "The cost of selling, such as advertising, and of running the company, such as offices and managers.",
      beware: "One company can include a cost here that another one shows in a different line.",
    },
    other_operating_expenses: {
      what: "The operating costs that have no line of their own in this table.",
      beware: "It is what the other lines leave over, so it can mix regular costs with costs of one time.",
    },
    operating_income: {
      what: "What the company earned from its business, before interest and income tax.",
      beware: "Accounting rules do not require this line, so some companies do not report it.",
    },
    interest_expense: {
      what: "What the debt of the company cost in the period.",
      beware: "Interest that became part of the cost of a building or a machine is usually not included.",
    },
    other_non_operating_income: {
      what: "What the company earned or lost outside its business, for example with investments.",
      beware:
        "It is what the other lines leave over, so it mixes different things, such as interest received.",
    },
    income_before_tax: {
      what: "What the company earned after all costs except income tax.",
      beware: "It includes gains and losses that happen only once, such as the sale of a building.",
    },
    income_tax: {
      what: "The income tax that belongs to the income of the period.",
      beware: "It is not the tax that the company paid in cash, because a part can be due in other years.",
    },
    other_income_after_tax: {
      what: "Income that the company adds after its income tax, such as its share in the profit of a company that it owns in part.",
      beware: "It is what the other lines leave over, and it is zero in most companies.",
    },
    income_from_continuing_operations: {
      what: "What the company earned after tax from the businesses that it keeps.",
      beware: "When a company leaves a large business, later filings also take it out of past years.",
    },
    income_from_discontinued_operations: {
      what: "What the company earned or lost after tax from a large business that it left or is about to sell.",
      beware: "It includes the gain or loss of the sale, so it can change a lot from one year to the next.",
    },
    net_income: {
      what: "What is left after all costs and taxes.",
      beware: "It is not cash, and it includes the part of other owners of the companies in the group.",
    },
    income_of_minority_owners: {
      what: "The part of net income that belongs to the other owners of companies that the group controls but does not own completely.",
      beware: "A negative number means that these owners take a part of a loss.",
    },
    net_income_to_parent: {
      what: "The part of net income that belongs to the shareholders of the parent company.",
      beware: "Many reports call this line “net income”, without the part of the other owners.",
    },
    preferred_dividends: {
      what: "What is taken from net income before the common shares get their part, mainly dividends of preferred shares.",
      beware: "It counts what belongs to the period, and the company can pay it in another one.",
    },
    net_income_to_common: {
      what: "The part of net income that belongs to the common shares.",
      beware: "Earnings per share start from this number, which can be lower than net income.",
    },
    ebit: {
      what: "What the company earned before the cost of its debt and before income tax.",
      beware: "It includes income outside the business, so it can differ from operating income.",
    },
    ebitda: {
      what: "What the company earned before interest, income tax, depreciation and amortization.",
      beware: "It is not cash, and companies often publish an “adjusted EBITDA” that adds back more costs.",
    },
    earnings_per_share: {
      what: "The part of the income that belongs to one common share.",
      beware: "It also changes when the number of shares changes, for example after share repurchases.",
    },
    diluted_earnings_per_share: {
      what: "Earnings per share as if options, stock awards and similar rights were already shares.",
      beware:
        "In a period with a loss it is usually equal to the basic number, because the rules leave those rights out.",
    },
    average_shares: {
      what: "The average number of common shares during the period.",
      beware:
        "After a split, the app counts old shares as new ones, so a past number can differ from its filing.",
    },
    diluted_average_shares: {
      what: "The average number of common shares, with those that options, stock awards and similar rights can add.",
      beware: "Rights that would make earnings per share higher are left out.",
    },
    dividends_per_share: {
      what: "The dividends for one common share in the period.",
      beware:
        "Some filings give the dividends that were announced and others those that were paid, often in another period.",
    },
    cash: {
      what: "Money in the bank, and very safe investments that become cash within about three months.",
      beware: "It is the amount of one day, and it can be very different some days before or after.",
    },
    short_term_investments: {
      what: "Securities and deposits that the company can turn into cash within about a year.",
      beware: "Some companies have many more securities in long-term investments.",
    },
    receivables: {
      what: "What customers still have to pay for goods and services that they already received.",
      beware: "The company takes away what it does not expect to collect, and that part is an estimate.",
    },
    inventories: {
      what: "Goods to sell, goods in production and materials.",
      beware:
        "Companies use different methods to value their goods, so the same goods can have different amounts.",
    },
    other_current_assets: {
      what: "The current assets that have no line of their own in this table, such as payments in advance.",
      beware: "It is what the other lines leave over, so its content differs from company to company.",
    },
    current_assets: {
      what: "Cash, and what the company expects to use or turn into cash within a year.",
      beware: "The limit is longer than a year if the company needs more time to make and sell its products.",
    },
    property_plant_and_equipment: {
      what: "Land, buildings, machines and other physical assets that the company uses, after depreciation.",
      beware: "It starts from what the company paid in the past, and not from the price of today.",
    },
    long_term_investments: {
      what: "Securities and parts of other companies that the company plans to keep for more than a year.",
      beware: "Some of them count at their market price and others at their cost.",
    },
    goodwill: {
      what: "What the company paid for other companies above the value of their identified assets less their debts.",
      beware: "It only comes from purchases, so the good name that a company made itself is not here.",
    },
    intangible_assets: {
      what: "Assets without a physical form, such as patents, brands and lists of customers, after amortization.",
      beware: "Brands and knowledge that the company created itself are mostly not included.",
    },
    other_non_current_assets: {
      what: "The long-term assets that have no line of their own in this table, such as leased assets and deferred tax.",
      beware: "It is what the other lines leave over, so its content differs from company to company.",
    },
    assets: {
      what: "Everything that the company has and that counts in its books.",
      beware: "Many amounts start from a past cost, so the total is not what the assets would sell for.",
    },
    payables: {
      what: "What the company owes to its suppliers for goods and services that it already received.",
      beware: "Some companies only report it together with other amounts that they owe.",
    },
    short_term_debt: {
      what: "Borrowed money that the company has to pay back within a year.",
      beware: "It includes the part of long-term debt that is due soon, and in some companies also leases.",
    },
    other_current_liabilities: {
      what: "The current liabilities that have no line of their own in this table, such as unpaid wages and taxes.",
      beware: "It is what the other lines leave over, so its content differs from company to company.",
    },
    current_liabilities: {
      what: "What the company has to pay or deliver within a year.",
      beware:
        "It includes payments that customers made in advance, which the company settles with goods or services.",
    },
    long_term_debt: {
      what: "Borrowed money that the company has to pay back after more than a year.",
      beware: "Some companies include leases in this line, and others show them in another one.",
    },
    other_non_current_liabilities: {
      what: "The long-term liabilities that have no line of their own in this table, such as leases, pensions and deferred tax.",
      beware: "It is what the other lines leave over, so its content differs from company to company.",
    },
    liabilities: {
      what: "Everything that the company owes, or still has to deliver, to others.",
      beware:
        "A payment that is only possible, such as in a court case, is not counted here, but the notes may describe it.",
    },
    temporary_equity: {
      what: "Shares that their owners may be able to give back to the company for money.",
      beware: "It stands between debt and equity, so total equity does not include it.",
    },
    equity_of_parent: {
      what: "The part of equity that belongs to the shareholders of the parent company.",
      beware: "It can be negative, for example after large losses or share repurchases.",
    },
    equity_of_minority_owners: {
      what: "The part of equity that belongs to the other owners of companies that the group controls but does not own completely.",
      beware: "It is an amount from the books, and not the price of that part.",
    },
    total_equity: {
      what: "What is left for the owners when the liabilities are taken from the assets.",
      beware: "It is an amount from the books, and the market value of the shares can be very different.",
    },
    liabilities_and_equity: {
      what: "Where the money for the assets came from: what the company owes, and what belongs to its owners.",
      beware: "It is always equal to total assets, so it does not add a new fact.",
    },
    total_debt: {
      what: "The borrowed money that the company still has to pay back, soon or after more than a year.",
      beware: "It leaves out operating leases, which some other sources include.",
    },
    net_debt: {
      what: "The debt that would be left if cash and short-term investments paid a part of it.",
      beware:
        "Long-term investments are not taken away, and it is negative if cash and short-term investments exceed the debt.",
    },
    invested_capital: {
      what: "The money of lenders and owners that works in the business, without its cash.",
      beware: "It uses the amounts of the books, and other sources can calculate it in another way.",
    },
    preferred_equity: {
      what: "Shares that get their dividends before the common shares.",
      beware: "Some balance sheets only show a small nominal amount, and not what the owners paid.",
    },
    shares_outstanding: {
      what: "The number of common shares that the shareholders own.",
      beware:
        "It comes from the cover of the filing, so it is usually some weeks newer than the end of the period.",
    },
    depreciation_and_amortization: {
      what: "The cost of machines, buildings, patents and other long-lived assets, spread over the years of their use.",
      beware:
        "This cost is not a payment, because the money for the assets leaves when the company pays for them.",
    },
    share_based_compensation: {
      what: "The part of the pay that employees get as shares or as rights to shares.",
      beware: "It takes no cash, but new shares make the part of each other shareholder smaller.",
    },
    other_operating_cash_flow: {
      what: "The other differences between net income and the cash of the business, such as bills that are not paid yet.",
      beware: "It is what the other lines leave over, so it mixes many different things.",
    },
    operating_cash_flow: {
      what: "The cash that the business brought in, less the cash that it used.",
      beware: "It can rise for a time just because the company pays its suppliers later.",
    },
    capital_expenditure: {
      what: "The cash that the company paid for land, buildings, machines and similar assets.",
      beware: "The table shows a payment as a positive number, although the money left the company.",
    },
    acquisitions: {
      what: "The cash that the company paid to buy other companies, less the cash that they had.",
      beware: "A purchase that the company paid with its own shares is not included.",
    },
    other_investing_cash_flow: {
      what: "The other cash from investments, or for them, such as securities that the company bought or sold.",
      beware: "It is what the other lines leave over, and a negative number means that money left.",
    },
    investing_cash_flow: {
      what: "The cash from the sale of assets and investments, less the cash paid for new ones.",
      beware:
        "A negative number is not a loss: it means that the company paid more for assets than it received.",
    },
    dividends_paid: {
      what: "The cash that the company paid to its shareholders as dividends.",
      beware: "It can include dividends of preferred shares and of other owners in the group.",
    },
    preferred_dividends_paid: {
      what: "The part of the dividends that belongs to the owners of preferred shares.",
      beware: "It can come from the notes, which may count dividends that were announced and not yet paid.",
    },
    share_repurchases: {
      what: "The cash that the company paid to buy its own shares.",
      beware:
        "The number of shares does not always fall, because employees can get new shares at the same time.",
    },
    net_borrowing: {
      what: "The money that the company borrowed, less the debt that it paid back.",
      beware: "A negative number means that it paid back more than it borrowed.",
    },
    other_financing_cash_flow: {
      what: "The other cash from lenders and owners, or for them, such as money for new shares.",
      beware: "It is what the other lines leave over, and a negative number means that money left.",
    },
    financing_cash_flow: {
      what: "The cash from lenders and owners, less the cash paid to them.",
      beware:
        "Paid debt, dividends and share repurchases all make it negative, and they are different decisions.",
    },
    exchange_effect: {
      what: "How much the cash in other currencies gained or lost when it is measured in the currency of the report.",
      beware: "No money moved: only the exchange rates changed.",
    },
    other_change_in_cash: {
      what: "Changes in cash outside the other lines, such as the cash of a business that the company is about to sell.",
      beware: "It is what the other lines leave over, and it is zero in most periods.",
    },
    change_in_cash: {
      what: "The cash at the end of the period, less the cash at its start.",
      beware:
        "It can include cash with a fixed purpose, so it can differ from the change of cash in the balance sheet.",
    },
    free_cash_flow: {
      what: "The operating cash flow that is left after the payments for buildings, machines and similar assets.",
      beware: "Accounting rules do not define it, so other sources can give another number.",
    },
    market_value: {
      what: "The price of all the common shares together.",
      beware: "It uses the price of one day, and another day gives another value.",
    },
  } as Readonly<Record<string, Explanation>>,
  ratios: {
    current_ratio: {
      what: "How many times the current assets cover what the company has to pay or deliver within a year.",
      beware: "Inventories count completely, also when it takes a long time to sell them.",
    },
    quick_ratio: {
      what: "How many times cash, short-term investments and receivables cover what the company has to pay or deliver within a year.",
      beware:
        "Advance payments from customers count as something to pay, although the company settles them with goods or services.",
    },
    cash_ratio: {
      what: "How many times cash and short-term investments cover what the company has to pay or deliver within a year.",
      beware: "It leaves out the cash that the business brings in during that year.",
    },
    days_of_inventory: {
      what: "About how many days goods stay in the company before it sells them.",
      beware: "It uses the average of two dates one year apart, so a season with more goods may not show.",
    },
    days_of_receivables: {
      what: "About how many days pass until the customers pay.",
      beware: "Sales that are paid at once also count, so customers with credit take longer than this.",
    },
    days_of_payables: {
      what: "About how many days the company takes to pay its suppliers.",
      beware:
        "It compares all unpaid bills with the cost of revenue, although some bills are for other costs.",
    },
    cash_conversion_cycle: {
      what: "About how many days pass between the payment to the suppliers and the payment of the customers.",
      beware: "A negative number means that customers pay before the company pays its suppliers.",
    },
    asset_turnover: {
      what: "How many times the revenue of 12 months covers the average assets.",
      beware: "Old assets have a low amount in the books, and this alone makes the number higher.",
    },
    gross_margin: {
      what: "The part of the revenue that is left after the cost of revenue.",
      beware: "Two companies are only comparable here if they put the same costs in the cost of revenue.",
    },
    operating_margin: {
      what: "The part of the revenue that is left after all operating costs.",
      beware: "It includes costs that happen only once, such as closing a factory.",
    },
    net_margin: {
      what: "The part of the revenue that is left as net income.",
      beware: "A gain of one time or a change of tax moves it, even if the business is the same.",
    },
    return_on_assets: {
      what: "Net income of 12 months, as a part of the average assets.",
      beware:
        "Interest is already taken from net income, so the ratio also depends on how much debt there is.",
    },
    return_on_equity: {
      what: "Net income of 12 months, as a part of the average equity of the shareholders.",
      beware:
        "Past losses and share repurchases make equity smaller, and this raises the ratio without more income.",
    },
    return_on_invested_capital: {
      what: "EBIT of 12 months after tax, as a part of the average money of lenders and owners in the business, without cash.",
      beware: "There is no single definition, so other sources can give another number.",
    },
    debt_to_equity: {
      what: "How many times the borrowed money covers the equity of the owners.",
      beware: "Losses and share repurchases make equity smaller, and this raises the ratio without new debt.",
    },
    debt_to_assets: {
      what: "The size of the debt, as a part of all assets.",
      beware: "Other liabilities, such as operating leases and unpaid bills, are not included.",
    },
    net_debt_to_ebitda: {
      what: "How many years of EBITDA equal the net debt.",
      beware: "EBITDA cannot all go to the debt, because interest, tax and new assets also take money.",
    },
    interest_coverage: {
      what: "How many times EBIT covers the interest of 12 months.",
      beware: "It does not count the debt itself, which the company also has to pay back.",
    },
    operating_leverage: {
      what: "How many percent EBIT changed for each percent that revenue changed.",
      beware: "It compares only two years, so events of one time also change it.",
    },
    financial_leverage: {
      what: "How many percent the net income of the common shares changed for each percent that EBIT changed.",
      beware: "It compares only two years, so a change of tax also moves it, and not only debt.",
    },
    total_leverage: {
      what: "How many percent the net income of the common shares changed for each percent that revenue changed.",
      beware: "It describes two past years, and the next change can be very different.",
    },
    market_value: {
      what: "The price of all the common shares together.",
      beware: "It uses the price of one day, and another day gives another value.",
    },
    enterprise_value: {
      what: "The price of the shares plus the net debt and the parts of other owners, so it measures the whole business.",
      beware:
        "Only the common shares count at their market price, and the other parts are amounts from the books.",
    },
    price_to_earnings: {
      what: "How many times the price of all common shares contains their net income of 12 months.",
      beware: "A gain or a loss of one time changes it, and it has no meaning with a loss.",
    },
    price_to_sales: {
      what: "How many times the price of all common shares contains the revenue of 12 months.",
      beware: "It does not count costs or debt, so companies with different margins are hard to compare.",
    },
    price_to_book: {
      what: "How many times the price of all common shares contains their equity in the books.",
      beware: "Brands and knowledge that the company created itself are mostly not in the books.",
    },
    enterprise_value_to_ebitda: {
      what: "How many times the enterprise value contains the EBITDA of 12 months.",
      beware: "EBITDA leaves out the cost of long-lived assets, which is much larger in some industries.",
    },
    free_cash_flow_yield: {
      what: "The free cash flow of 12 months, as a part of the price of all common shares.",
      beware: "A year with unusually many or few new assets changes it a lot.",
    },
    dividend_yield: {
      what: "The dividends of 12 months, as a part of the price of all common shares.",
      beware: "It uses past dividends, and it also rises when the price of the shares falls.",
    },
  } as Readonly<Record<string, Explanation>>,
  methods: {
    last_year: {
      what: "The simplest forecast: each quarter repeats the same quarter of the year before.",
      beware: "It expects no growth and no fall.",
    },
    last_year_with_change: {
      what: "The same quarter of the year before, raised or lowered by the average percent change of the last four quarters.",
      beware: "One unusual quarter in the last year changes all the forecasts.",
    },
    holt_winters: {
      what: "A forecast that follows the level of the revenue, its trend and its seasons.",
      beware: "It continues what the past quarters show, so it reacts late when the trend turns.",
    },
    theta: {
      what: "A forecast that starts from the newest level, adds a part of the long trend, and repeats the seasons.",
      beware:
        "Apart from the seasons, it adds equal amounts, so it does not follow a growth that gets faster or slower.",
    },
  },
  words: {
    error: {
      what: "How far the past forecasts were from the real numbers on average, in percent of the real numbers.",
      beware: "A small error in the past does not promise a small error in the future.",
    },
    range: {
      what: "The numbers around the forecast, in a range wide enough to hold at least 80% of the newest past errors.",
      beware:
        "The real number can be outside the range, and the next error can be larger than all past ones.",
    },
    annual_report: {
      what: "The report that a company files with the SEC once a year, with audited statements and a description of its business and risks.",
      beware:
        "The audit says whether the statements follow the accounting rules, and it does not promise future results.",
    },
    quarterly_report: {
      what: "The report that a company files with the SEC after each of the first three quarters of its fiscal year.",
      beware: "Its statements are usually not audited, and the fourth quarter has no such report.",
    },
    amended_report: {
      what: "A later filing that corrects or completes an earlier report.",
      beware: "It can contain only the parts that changed, and not the whole report.",
    },
    cnbv_quarterly_report: {
      what: "The report that a company listed in Mexico files with the CNBV after each quarter, with statements under IFRS.",
      beware: "Its statements are not audited. The fourth quarter gets a second report after the audit.",
    },
    cnbv_audited_report: {
      what: "The report of the fourth quarter that a company files with the CNBV again, after the audit of its year.",
      beware: "It arrives months after the first report of that quarter, and some of its numbers can differ.",
    },
    data_file: {
      what: "The report for the CNBV is a data file, and not a page. The tag says what the number is, and the fact is its mark in the file.",
      beware: "The app has no link that opens the file at the CNBV.",
    },
    ifrs: {
      what: "The International Financial Reporting Standards, the accounting rules of Mexico and of most other countries.",
      beware:
        "Companies in the United States follow other rules, US GAAP. Some lines differ between the two, so their numbers are not directly comparable.",
    },
    us_gaap: {
      what: "The accounting rules that companies in the United States follow.",
      beware:
        "Most other countries follow IFRS. Some lines differ between the two, so their numbers are not directly comparable.",
    },
    second_reading: {
      what: "The SEC publishes the numbers that it read from each report. The numbers of this company were compared with them, and with each other.",
      beware:
        "This finds errors of reading. It does not tell whether the company reported the right numbers.",
    },
    annual_reading: {
      what: "The company also sends its annual report to the SEC. Its yearly numbers were compared with the numbers that the SEC read from that report.",
      beware:
        "The two reports can give another number for the same line. The quarters were compared only with each other.",
    },
    own_numbers: {
      what: "No second reading of these reports is public. The numbers were compared with each other: totals with lines, and years with quarters.",
      beware: "This finds fewer errors of reading than a comparison with a second reading.",
    },
    period: {
      what: "The last day of the quarter or year that the report is about.",
      beware:
        "Fiscal years end in different months, so the same quarter can be another part of the year in two companies.",
    },
    filed: {
      what: "The day on which the company gave the report to the regulator, which makes it public.",
      beware: "Many companies announce their main results some days or weeks before.",
    },
    standard: {
      what: "The same lines for all companies, so that they can be compared.",
      beware: "Some lines are calculated, so their names and amounts can differ from the filing.",
    },
    reported: {
      what: "The lines of one filing, with the names and the order that the company chose.",
      beware: "The same name can mean different things in two companies.",
    },
  },
  /** Parts that most reports have. */
  sections: {
    business: {
      what: "What the company does, what it sells, and where it competes.",
      beware: "The company describes itself here.",
    },
    risk_factors: {
      what: "What could harm the company or its shares, as the company sees it.",
      beware: "It usually does not say how probable each risk is.",
    },
    discussion: {
      what: "How the managers explain the results, the cash and the debt of the company.",
      beware: "It is the view of the company, and it is not a part of the audited statements.",
    },
    market_risk: {
      what: "How changes in interest rates, exchange rates and other prices could affect the company.",
      beware: "The amounts come from assumptions of the company, such as a change of one percentage point.",
    },
    statements: {
      what: "The financial statements, with notes that explain how the company counts.",
      beware: "Some companies put the statements in another part of the report.",
    },
    controls: {
      what: "How the company checks that its reports are correct and complete.",
      beware: "Such checks make errors less probable, but they cannot rule them out.",
    },
    legal: {
      what: "Court cases and similar processes that can be important for the company.",
      beware: "Small cases are often left out, and the result of a case is not known before it ends.",
    },
  },
};
