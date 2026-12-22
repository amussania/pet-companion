-- Claims a waiting job for a worker. No row: it is not waiting (already done, running, failed,
-- or deleted), so a repeated queue message is harmless.
UPDATE art_jobs SET status = 'running', attempts = attempts + 1, started_at = $2
WHERE id = $1 AND status = 'queued'
RETURNING account_id, photo_id, parent_job_id, species, size_hint, tweaks
