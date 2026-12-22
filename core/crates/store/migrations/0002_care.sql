-- 0002: what M4 keeps between runs. Forward only: never edit a shipped migration, add a new one.
-- Times are UTC seconds; local_day is the device's local calendar day (days since 1970-01-01).

-- How the pet feels, when it was last with the person and last fed, and any rest or pause
-- (F-12, F-13, F-33). Rule 1: no column for health, weight or anything that runs out.
CREATE TABLE care_states (
    pet_id               TEXT    NOT NULL PRIMARY KEY REFERENCES pets (id),
    mood                 TEXT    NOT NULL,
    last_interaction_utc INTEGER NOT NULL,
    last_fed_utc         INTEGER NOT NULL,
    hello_day            INTEGER,
    away_kind            TEXT    CHECK (away_kind IN ('rest', 'pause')),
    away_since_utc       INTEGER,
    away_until_utc       INTEGER,
    CHECK ((away_kind IS NULL) = (away_since_utc IS NULL)),
    CHECK (away_until_utc IS NULL OR away_kind IS NOT NULL)
) STRICT;

-- How the pet is drawn and where it lives on screen (F-01, F-06). The painting itself is a file
-- in the app's private art folder; only its name is kept here.
CREATE TABLE looks (
    pet_id          TEXT    NOT NULL PRIMARY KEY REFERENCES pets (id),
    species         TEXT    NOT NULL CHECK (species IN ('dog', 'cat')),
    template_id     TEXT    NOT NULL,
    painting_job_id TEXT,
    art_file        TEXT,
    spot_x          INTEGER NOT NULL CHECK (spot_x BETWEEN 0 AND 1000),
    spot_y          INTEGER NOT NULL CHECK (spot_y BETWEEN 0 AND 1000),
    met             INTEGER NOT NULL CHECK (met IN (0, 1))
) STRICT;

-- Settings the person changed. A key that is not here has its default.
CREATE TABLE settings (
    key   TEXT NOT NULL PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

-- Every reminder the pet brought (F-20). Rule 3's daily cap counts these rows, so a restart can
-- never lose count. The UNIQUE key also stops the same kind twice in a day.
CREATE TABLE pet_reminders (
    local_day   INTEGER NOT NULL,
    kind        TEXT    NOT NULL CHECK (kind IN ('water', 'stretch', 'bedtime')),
    sent_at_utc INTEGER NOT NULL,
    PRIMARY KEY (local_day, kind)
) STRICT, WITHOUT ROWID;
