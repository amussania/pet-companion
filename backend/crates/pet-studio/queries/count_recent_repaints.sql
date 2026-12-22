-- Plan repaints of this account since $2: deleted ones count, existing failed ones do not.
SELECT count(*) AS "n!"
FROM studio_usage u
LEFT JOIN art_jobs j ON j.id = u.job_id
WHERE u.account_id = $1 AND u.kind = 'repaint' AND u.at > $2
  AND (j.id IS NULL OR j.status <> 'failed')
