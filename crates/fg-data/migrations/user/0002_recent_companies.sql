-- Companies that the user opened. The highest number is the last one.
CREATE TABLE recent_companies (
    id TEXT NOT NULL PRIMARY KEY,
    opened INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
