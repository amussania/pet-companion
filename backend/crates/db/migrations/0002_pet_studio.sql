-- M3 pet studio schema (F-03 coat from a photo and the tweak step, F-04 artist likeness check).
-- Forward only: never edit this file once it has shipped; add 0003_*.sql instead.
-- All times are timestamptz written by the application clock in UTC (CLAUDE.md section 6).
--
-- Privacy: no table holds a URL. Files live in private object storage under
-- accounts/{account_id}/studio/... with random (UUID v4) names, and are only ever reached through
-- short-lived signed URLs made on request. Every row hangs off an account and goes when the account
-- is deleted (X-02): the pet-studio export-and-delete source removes it explicitly, and the
-- ON DELETE CASCADE below is the backstop.
-- Body templates are a fixed list in code (pet-studio templates.rs), not a table.

-- A photo the owner uploaded of their pet. Type and size were checked from the bytes themselves
-- before anything was stored. pet_id is the pet's id from the shared core (pets live on the
-- devices and sync later); it is not a foreign key yet.
CREATE TABLE photos (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    pet_id uuid NOT NULL,
    object_key text NOT NULL UNIQUE CHECK (object_key LIKE 'accounts/%/studio/photos/%'),
    content_type text NOT NULL CHECK (content_type IN ('image/jpeg', 'image/png', 'image/webp')),
    byte_size integer NOT NULL CHECK (byte_size > 0),
    uploaded_at timestamptz NOT NULL
);
CREATE INDEX photos_account_id_idx ON photos (account_id);

-- One painting attempt. A first painting, a repaint from the tweak step ("does this look like
-- them?"), or a later repaint. The owner's answer to the tweak step is stored on the job:
-- adjustments (small fixes applied when the pet is drawn) or a request for a repaint, which is a
-- new job whose parent is this one.
CREATE TABLE art_jobs (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    pet_id uuid NOT NULL,
    -- The source photo. A photo the owner deletes leaves its paintings in place.
    photo_id uuid REFERENCES photos (id) ON DELETE SET NULL,
    parent_job_id uuid REFERENCES art_jobs (id) ON DELETE SET NULL,
    kind text NOT NULL CHECK (kind IN ('first_painting', 'tweak_repaint', 'repaint')),
    -- Chooses the tone of the copy shown with this job (Home or Forever, X-04).
    pet_mode text NOT NULL CHECK (pet_mode IN ('home', 'forever')),
    -- What the owner told us, as fixed choices (never free text): species and size.
    species text NOT NULL CHECK (species IN ('dog', 'cat')),
    size_hint text CHECK (size_hint IN ('small', 'medium', 'large')),
    -- Structured tweaks this painting must apply (coat, eye colour, markings, ears), validated
    -- against fixed choices in code. '{}' for a first painting.
    tweaks jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(tweaks) = 'object'),
    status text NOT NULL CHECK (status IN ('queued', 'running', 'done', 'failed')),
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    template text CHECK (template IN ('dog_small', 'dog_medium', 'dog_large', 'cat')),
    template_source text CHECK (template_source IN ('generator', 'owner_hints', 'owner_tweak')),
    art_object_key text UNIQUE CHECK (art_object_key LIKE 'accounts/%/studio/art/%'),
    art_content_type text CHECK (art_content_type IN ('image/png', 'image/jpeg', 'image/webp')),
    -- A fixed failure code (never provider text, never personal data).
    failure_code text CHECK (failure_code IN ('generator_unavailable', 'generator_refused', 'generator_failed', 'photo_missing', 'bad_output', 'storage_unavailable', 'queue_unavailable')),
    -- The tweak step: the owner's answer and any adjustments kept without a repaint.
    owner_answer text CHECK (owner_answer IN ('looks_right', 'adjusted', 'repaint_requested')),
    adjustments jsonb NOT NULL DEFAULT '{}'::jsonb CHECK (jsonb_typeof(adjustments) = 'object'),
    answered_at timestamptz,
    created_at timestamptz NOT NULL,
    started_at timestamptz,
    finished_at timestamptz,
    CHECK ((status = 'done') = (art_object_key IS NOT NULL)),
    CHECK ((art_object_key IS NULL) = (art_content_type IS NULL)),
    CHECK ((status = 'failed') = (failure_code IS NOT NULL)),
    CHECK ((status = 'done') = (template IS NOT NULL AND template_source IS NOT NULL)),
    CHECK ((owner_answer IS NULL) = (answered_at IS NULL)),
    CHECK (owner_answer IS NULL OR status = 'done'),
    CHECK (kind <> 'first_painting' OR (parent_job_id IS NULL AND tweaks = '{}'::jsonb))
);
CREATE INDEX art_jobs_account_id_idx ON art_jobs (account_id);
CREATE INDEX art_jobs_parent_job_id_idx ON art_jobs (parent_job_id);
-- One first painting per pet (repaints and tweak repaints are counted against config limits).
CREATE UNIQUE INDEX art_jobs_one_first_painting_per_pet ON art_jobs (account_id, pet_id) WHERE kind = 'first_painting';

-- What each account has used of the painting limits (F-03), so deleting a painting never gives a
-- limit back (otherwise deleting and repainting would mean unlimited paid generations). One row
-- per job created. A job that failed and still exists does not count; a deleted job always counts
-- (its job_id is set to NULL). Rows go only with the account (rule 10); they hold no photo or art.
CREATE TABLE studio_usage (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    pet_id uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('first_painting', 'tweak_repaint', 'repaint')),
    job_id uuid UNIQUE REFERENCES art_jobs (id) ON DELETE SET NULL,
    at timestamptz NOT NULL
);
CREATE INDEX studio_usage_account_idx ON studio_usage (account_id, kind, at);
CREATE INDEX studio_usage_pet_idx ON studio_usage (account_id, pet_id, kind);

-- Accounts that hold the likeness artist role (F-04). There is no API that grants it and no
-- account is seeded: AV grants it by hand when an artist is hired (docs/OPEN_QUESTIONS.md).
CREATE TABLE studio_artists (
    account_id uuid PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
    granted_at timestamptz NOT NULL
);

-- The artist likeness check queue (F-04). Only a finished painting whose owner opted in and paid
-- (or was granted the check) enters, once. Artists claim the oldest waiting entry.
CREATE TABLE artist_queue (
    id uuid PRIMARY KEY,
    job_id uuid NOT NULL UNIQUE REFERENCES art_jobs (id) ON DELETE CASCADE,
    -- The owner of the job (for export and deletion).
    account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    -- How the check was unlocked. 'payment' arrives with billing in M8.
    unlocked_by text NOT NULL CHECK (unlocked_by IN ('payment', 'grant')),
    status text NOT NULL CHECK (status IN ('waiting', 'claimed', 'returned')),
    -- The artist working on it. An artist who deletes their account releases it (SET NULL and
    -- the studio source puts the entry back to waiting).
    claimed_by uuid REFERENCES accounts (id) ON DELETE SET NULL,
    claimed_at timestamptz,
    fixed_art_object_key text UNIQUE CHECK (fixed_art_object_key LIKE 'accounts/%/studio/art/%'),
    queued_at timestamptz NOT NULL,
    returned_at timestamptz,
    CHECK (status <> 'claimed' OR (claimed_by IS NOT NULL AND claimed_at IS NOT NULL)),
    CHECK (status <> 'waiting' OR (claimed_by IS NULL AND claimed_at IS NULL)),
    CHECK ((status = 'returned') = (returned_at IS NOT NULL)),
    CHECK (status <> 'returned' OR fixed_art_object_key IS NOT NULL)
);
CREATE INDEX artist_queue_waiting_idx ON artist_queue (queued_at, id) WHERE status = 'waiting';
CREATE INDEX artist_queue_account_id_idx ON artist_queue (account_id);
CREATE INDEX artist_queue_claimed_by_idx ON artist_queue (claimed_by);

-- Audit log of the internal review page: who looked at or changed which job, and when. Written in
-- the same transaction as the view or change, so neither can happen without its log line; a
-- refused attempt by an artist is written on its own. Holds
-- ids and an action name only, never photo contents, URLs or personal data.
-- QC-NOTE: retention is open (docs/OPEN_QUESTIONS.md 2026-12-22). Today rows go with the job's
-- owner account and with the artist's account (rule 10), so an artist who leaves takes their
-- audit trail with them.
CREATE TABLE artist_review_log (
    id uuid PRIMARY KEY,
    artist_account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    job_id uuid REFERENCES art_jobs (id) ON DELETE CASCADE,
    -- refused_view / refused_change: an artist asked for a job they do not hold the claim on (the
    -- job id is kept when such a job exists). Written in its own transaction, so it survives the
    -- refusal.
    action text NOT NULL CHECK (action IN ('list_queue', 'claim', 'view', 'upload_fix', 'release', 'return', 'refused_view', 'refused_change')),
    at timestamptz NOT NULL,
    CHECK (action <> 'list_queue' OR job_id IS NULL),
    CHECK (action IN ('list_queue', 'refused_view', 'refused_change') OR job_id IS NOT NULL)
);
CREATE INDEX artist_review_log_artist_idx ON artist_review_log (artist_account_id);
CREATE INDEX artist_review_log_job_idx ON artist_review_log (job_id);
