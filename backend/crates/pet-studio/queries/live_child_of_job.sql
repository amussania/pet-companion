-- A repaint of this job that has not failed (one live repaint per painting at a time).
SELECT id FROM art_jobs WHERE parent_job_id = $1 AND status <> 'failed' LIMIT 1
