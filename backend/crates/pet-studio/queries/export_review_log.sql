-- Audit lines about the account's jobs (who looked at them, and when) and lines the account
-- wrote as an artist.
SELECT l.id, l.artist_account_id, l.job_id, l.action, l.at
FROM artist_review_log l
WHERE l.artist_account_id = $1
   OR l.job_id IN (SELECT id FROM art_jobs WHERE account_id = $1)
ORDER BY l.at, l.id
