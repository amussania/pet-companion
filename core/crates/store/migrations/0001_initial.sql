-- 0001: pets, days together, memories. Forward only: never edit a shipped migration, add a new one.
-- Times are UTC seconds; local_day is the device's local calendar day (days since 1970-01-01).

-- X-04: mode is required, checked, and has no default.
CREATE TABLE pets (
    id                   TEXT    NOT NULL PRIMARY KEY CHECK (length(trim(id)) > 0),
    name                 TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    mode                 TEXT    NOT NULL CHECK (mode IN ('home', 'forever')),
    energy               TEXT    NOT NULL,
    affection            TEXT    NOT NULL,
    sleep_spot           TEXT    NOT NULL,
    favourite_toy        TEXT,
    head_tilt            INTEGER NOT NULL CHECK (head_tilt IN (0, 1)),
    whistle_reaction     INTEGER NOT NULL CHECK (whistle_reaction IN (0, 1)),
    zoomies_after_dinner INTEGER NOT NULL CHECK (zoomies_after_dinner IN (0, 1)),
    created_at_utc       INTEGER NOT NULL
) STRICT;

-- F-19, rule 2: one row per local day with any interaction. The count is the number of rows.
-- Rows are only ever inserted (INSERT OR IGNORE), so the count can never go down.
CREATE TABLE interaction_days (
    pet_id    TEXT    NOT NULL REFERENCES pets (id),
    local_day INTEGER NOT NULL,
    PRIMARY KEY (pet_id, local_day)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER interaction_days_never_updated
BEFORE UPDATE ON interaction_days
BEGIN
    SELECT RAISE(ABORT, 'rule 2: days together rows are never changed');
END;

CREATE TRIGGER interaction_days_never_removed
BEFORE DELETE ON interaction_days
BEGIN
    SELECT RAISE(ABORT, 'rule 2: days together rows are never removed');
END;

-- Memories the person keeps. Never removed because of payment (rule 9).
CREATE TABLE memories (
    id             TEXT    NOT NULL PRIMARY KEY CHECK (length(trim(id)) > 0),
    pet_id         TEXT    NOT NULL REFERENCES pets (id),
    created_at_utc INTEGER NOT NULL,
    kind           TEXT    NOT NULL CHECK (kind IN ('note', 'photo', 'moment')),
    body           TEXT    NOT NULL
) STRICT;

CREATE INDEX memories_by_pet ON memories (pet_id, created_at_utc);
