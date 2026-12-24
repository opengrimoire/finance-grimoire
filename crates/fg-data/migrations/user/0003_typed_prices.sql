-- Prices that the user typed, one for each listed share of a company. All of a company have the same day.
CREATE TABLE typed_prices (
    company TEXT NOT NULL,
    ticker TEXT NOT NULL,
    day TEXT NOT NULL,
    -- An exact decimal in dollars. A number of SQLite would round it.
    value TEXT NOT NULL,
    PRIMARY KEY (company, ticker)
) STRICT, WITHOUT ROWID;
