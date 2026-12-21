-- M2 accounts schema (X-01 age gate and parental consent, X-02 export and delete).
-- Forward only: never edit this file once it has shipped; add 0002_*.sql instead.
-- All times are timestamptz written by the application clock in UTC (CLAUDE.md section 6).

-- A parent consent request, opened by the child's device after the age gate said under 18. The
-- endpoint cannot prove that (the child has no account yet); it is capped per parent email.
-- Holds the parent contact needed to ask for consent and nothing about the child.
-- Unclaimed requests are purged once they expire.
CREATE TABLE parental_consent_requests (
    id uuid PRIMARY KEY,
    parent_email text NOT NULL CHECK (parent_email = lower(parent_email) AND length(parent_email) BETWEEN 3 AND 254),
    email_token_hash bytea NOT NULL UNIQUE CHECK (length(email_token_hash) = 32),
    claim_secret_hash bytea NOT NULL CHECK (length(claim_secret_hash) = 32),
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    CHECK (expires_at > created_at)
);

-- The consent record (rule 11): who gave it, how they were verified, and when.
CREATE TABLE parental_consents (
    id uuid PRIMARY KEY,
    request_id uuid NOT NULL UNIQUE REFERENCES parental_consent_requests (id) ON DELETE CASCADE,
    parent_email text NOT NULL CHECK (parent_email = lower(parent_email) AND length(parent_email) BETWEEN 3 AND 254),
    verification_method text NOT NULL CHECK (length(verification_method) BETWEEN 1 AND 64),
    verification_reference text NOT NULL CHECK (length(verification_reference) BETWEEN 1 AND 256),
    given_at timestamptz NOT NULL
);

-- One account per person. A minor account cannot exist without a consent record:
-- the CHECK constraints below hold even against a direct INSERT that skips the service.
CREATE TABLE accounts (
    id uuid PRIMARY KEY,
    email text NOT NULL UNIQUE CHECK (email = lower(email) AND length(email) BETWEEN 3 AND 254),
    password_hash text NOT NULL CHECK (password_hash LIKE '$argon2id$%'),
    age_band text NOT NULL CHECK (age_band IN ('adult', 'minor')),
    -- The date a minor turns 18 (minors only). Adults store no birth date at all.
    adult_from date,
    -- Each consent record can create exactly one account. RESTRICT: a consent in use is never
    -- removed out from under its account; account deletion removes the account first.
    parental_consent_id uuid UNIQUE REFERENCES parental_consents (id) ON DELETE RESTRICT,
    failed_logins integer NOT NULL DEFAULT 0 CHECK (failed_logins >= 0),
    locked_until timestamptz,
    created_at timestamptz NOT NULL,
    CONSTRAINT minor_needs_parental_consent CHECK ((age_band = 'minor') = (parental_consent_id IS NOT NULL)),
    CONSTRAINT minor_has_adult_from CHECK ((age_band = 'minor') = (adult_from IS NOT NULL))
);

-- Sign-in sessions. Only a SHA-256 hash of the bearer token is stored. Sessions expire and can
-- be revoked; deleting the account deletes them.
CREATE TABLE sessions (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    CHECK (expires_at > created_at)
);
CREATE INDEX sessions_account_id_idx ON sessions (account_id);

-- Proof that a deletion happened, returned to the person who asked for it.
-- No account id, email or any other personal data is kept here.
CREATE TABLE deletion_receipts (
    id uuid PRIMARY KEY,
    deleted_at timestamptz NOT NULL
);
