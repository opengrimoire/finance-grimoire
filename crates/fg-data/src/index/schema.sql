-- The local index. Everything here is made from the files of the companies, so there are no migrations:
-- another version starts with an empty database.

-- What the rows of a company were made from.
CREATE TABLE companies (
    id TEXT PRIMARY KEY,
    origin TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- The periods of a company, from the oldest to the newest.
CREATE TABLE columns (
    company TEXT NOT NULL REFERENCES companies ON DELETE CASCADE,
    position INTEGER NOT NULL,
    year INTEGER NOT NULL,
    span TEXT NOT NULL,
    period_start TEXT,
    period_end TEXT NOT NULL,
    published TEXT,
    PRIMARY KEY (company, position)
) STRICT, WITHOUT ROWID;

-- What a table shows for one measure in one period. A number is `value / 10^scale`. One that does not fit
-- in 64 bits is a text.
CREATE TABLE cells (
    company TEXT NOT NULL REFERENCES companies ON DELETE CASCADE,
    measure TEXT NOT NULL,
    position INTEGER NOT NULL,
    state TEXT NOT NULL,
    reason TEXT,
    value INTEGER,
    scale INTEGER,
    long_value TEXT,
    unit TEXT,
    PRIMARY KEY (company, measure, position)
) STRICT, WITHOUT ROWID;

-- The complete figures of one period with all their inputs, as compressed JSON.
CREATE TABLE figures (
    company TEXT NOT NULL REFERENCES companies ON DELETE CASCADE,
    position INTEGER NOT NULL,
    content BLOB NOT NULL,
    PRIMARY KEY (company, position)
) STRICT;

-- Calculations with two filings when no number proves that they have the same basis.
CREATE TABLE assumptions (
    company TEXT NOT NULL REFERENCES companies ON DELETE CASCADE,
    measure TEXT NOT NULL,
    year INTEGER NOT NULL,
    quarter INTEGER NOT NULL,
    twelve_months INTEGER NOT NULL,
    one TEXT NOT NULL,
    other TEXT NOT NULL,
    PRIMARY KEY (company, measure, year, quarter, twelve_months, one, other)
) STRICT, WITHOUT ROWID;
