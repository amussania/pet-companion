-- Tweak repaints of this pet that count against the included number: deleted ones count, a job
-- that failed and still exists does not.
SELECT count(*) AS "n!"
FROM studio_usage u
LEFT JOIN art_jobs j ON j.id = u.job_id
WHERE u.account_id = $1 AND u.pet_id = $2 AND u.kind = 'tweak_repaint'
  AND (j.id IS NULL OR j.status <> 'failed')
