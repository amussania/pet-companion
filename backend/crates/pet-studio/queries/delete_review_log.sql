DELETE FROM artist_review_log
WHERE artist_account_id = $1
   OR job_id IN (SELECT id FROM art_jobs WHERE account_id = $1)
