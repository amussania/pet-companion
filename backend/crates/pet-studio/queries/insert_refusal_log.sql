-- A refused attempt by an artist. The job id is kept only if such a job exists.
INSERT INTO artist_review_log (id, artist_account_id, job_id, action, at)
VALUES ($1, $2, (SELECT id FROM art_jobs WHERE id = $3), $4, $5)
