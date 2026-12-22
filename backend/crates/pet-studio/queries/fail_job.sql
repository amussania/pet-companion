UPDATE art_jobs SET status = 'failed', failure_code = $2, finished_at = $3
WHERE id = $1 AND status = 'running'
