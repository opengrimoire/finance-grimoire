-- The local index. Everything here is made from the files of the companies, so there are no migrations:
-- another version starts with an empty database.

-- What the rows of a company were made from.
CREATE TABLE companies (
    id TEXT PRIMARY KEY,
    origin TEXT NOT NULL,
    -- What the list of companies shows, as JSON. A company without any period has none.
    summary TEXT,
    -- Its shares and prices, as compressed JSON.
    market BLOB NOT NULL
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

-- What a table shows for one measure or ratio in one period. A number is `value / 10^scale`. One that does not fit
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
    restated INTEGER NOT NULL,
    PRIMARY KEY (company, measure, position)
) STRICT, WITHOUT ROWID;

-- The complete figures of one period with all their inputs, as compressed JSON.
CREATE TABLE figures (
    company TEXT NOT NULL REFERENCES companies ON DELETE CASCADE,
    position INTEGER NOT NULL,
    content BLOB NOT NULL,
    PRIMARY KEY (company, position)
) STRICT;

-- The statements of each filing as the company wrote them, as compressed JSON.
CREATE TABLE reported (
    company TEXT NOT NULL REFERENCES companies ON DELETE CASCADE,
    accession TEXT NOT NULL,
    statement TEXT NOT NULL,
    filed TEXT NOT NULL,
    content BLOB NOT NULL,
    PRIMARY KEY (company, accession, statement)
) STRICT;

-- The forecast of the revenue with all its tests, as compressed JSON. It is there after the first question for it.
CREATE TABLE forecasts (
    company TEXT PRIMARY KEY NOT NULL REFERENCES companies ON DELETE CASCADE,
    content BLOB NOT NULL
) STRICT;
