-- The account's likeness checks. Which artist holds a claim is shown as an opaque id.
SELECT id, job_id, unlocked_by, status, claimed_by, claimed_at, fixed_art_object_key, queued_at, returned_at
FROM artist_queue WHERE account_id = $1 ORDER BY queued_at, id
