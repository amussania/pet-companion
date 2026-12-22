-- A job enters the artist queue once: a repeat changes nothing and returns no row.
INSERT INTO artist_queue (id, job_id, account_id, unlocked_by, status, queued_at)
VALUES ($1, $2, $3, $4, 'waiting', $5)
ON CONFLICT (job_id) DO NOTHING
RETURNING id
