-- The queue refused the job after it was created: record it so the owner can retry.
UPDATE art_jobs SET status = 'failed', failure_code = 'queue_unavailable', finished_at = $2
WHERE id = $1 AND status = 'queued'
