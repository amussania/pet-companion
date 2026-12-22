-- The pet's first painting as recorded in the usage ledger (it stays there if the painting is
-- deleted), with its job's status while the job exists.
SELECT u.job_id AS "job_id?", j.status AS "status?"
FROM studio_usage u
LEFT JOIN art_jobs j ON j.id = u.job_id
WHERE u.account_id = $1 AND u.pet_id = $2 AND u.kind = 'first_painting'
