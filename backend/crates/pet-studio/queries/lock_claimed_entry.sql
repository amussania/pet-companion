-- The entry for a job, only if this artist holds the claim.
SELECT q.id, q.fixed_art_object_key, j.account_id
FROM artist_queue q
JOIN art_jobs j ON j.id = q.job_id
WHERE q.job_id = $1 AND q.status = 'claimed' AND q.claimed_by = $2
FOR UPDATE OF q
