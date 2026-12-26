-- M5 family schema (F-24 family circle, F-25 and X-11 the care feed, rules 10 and 16).
-- Forward only: never edit this file once it has shipped; add 0004_*.sql instead.
-- All times are timestamptz written by the application clock in UTC (CLAUDE.md section 6).
--
-- Every row hangs off an account and goes when that account is deleted (X-02): the family
-- export-and-delete source removes it explicitly, and ON DELETE CASCADE is the backstop.
-- How many people fit in a circle is not here: it comes from config, per plan.

-- One pet shared by its owner with a few people. pet_id is the pet's id from the shared core (not
-- a foreign key yet, as in 0002). pet_mode chooses the tone of the care lines (X-04).
CREATE TABLE family_circles (
    id uuid PRIMARY KEY,
    owner_account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    pet_id uuid NOT NULL,
    pet_mode text NOT NULL CHECK (pet_mode IN ('home', 'forever')),
    created_at timestamptz NOT NULL,
    UNIQUE (owner_account_id, pet_id)
);

-- Who is in a circle, the owner included. A row exists only once both sides said yes: agreed_at is
-- the person's own yes, joined_at the owner's. display_name is what the circle calls them ("Didi");
-- it is the only family-written text that reaches the care feed, and is checked before it is stored.
CREATE TABLE family_members (
    id uuid PRIMARY KEY,
    circle_id uuid NOT NULL REFERENCES family_circles (id) ON DELETE CASCADE,
    account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    display_name text NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 24),
    agreed_at timestamptz NOT NULL,
    joined_at timestamptz NOT NULL,
    CHECK (joined_at >= agreed_at),
    UNIQUE (circle_id, account_id)
);
-- Two people in one circle cannot go by the same name, so nobody can pass for somebody else.
CREATE UNIQUE INDEX family_members_name_idx ON family_members (circle_id, lower(display_name));
CREATE INDEX family_members_account_id_idx ON family_members (account_id);

-- An invite the owner made, and the invited person's yes once they give it. It becomes a
-- family_members row when the owner confirms who answered, and is deleted then, when either side
-- calls it off, or after it expires. Only a SHA-256 hash of the code is stored.
CREATE TABLE family_invites (
    id uuid PRIMARY KEY,
    circle_id uuid NOT NULL REFERENCES family_circles (id) ON DELETE CASCADE,
    code_hash bytea NOT NULL UNIQUE CHECK (length(code_hash) = 32),
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    accepted_by uuid REFERENCES accounts (id) ON DELETE CASCADE,
    display_name text CHECK (char_length(display_name) BETWEEN 1 AND 24),
    accepted_at timestamptz,
    CHECK (expires_at > created_at),
    CHECK ((accepted_by IS NULL) = (display_name IS NULL)),
    CHECK ((accepted_by IS NULL) = (accepted_at IS NULL))
);
CREATE INDEX family_invites_circle_id_idx ON family_invites (circle_id);
CREATE INDEX family_invites_accepted_by_idx ON family_invites (accepted_by);

-- Care that happened, for the feed and the family widget (rule 16). There is no column for text and
-- none for anything expected, due or not done: a row can only say who did what, and when. id is
-- made by the device, so sending the same care twice adds one row. Kept for the rolling feed window.
CREATE TABLE care_events (
    member_id uuid NOT NULL REFERENCES family_members (id) ON DELETE CASCADE,
    id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('biscuit', 'curd_rice', 'petting')),
    at timestamptz NOT NULL,
    PRIMARY KEY (member_id, id)
);
CREATE INDEX care_events_at_idx ON care_events (at);
