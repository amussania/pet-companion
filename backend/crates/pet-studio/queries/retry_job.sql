-- Puts a failed job back to waiting if it has attempts left. (Attempts count worker runs only, so
-- a job the queue refused never used one.)
UPDATE art_jobs SET status = 'queued', failure_code = NULL, finished_at = NULL
WHERE id = $1 AND account_id = $2 AND status = 'failed' AND attempts < $3
RETURNING id
