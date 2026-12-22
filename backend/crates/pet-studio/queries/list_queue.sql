-- What an artist sees in the queue: ids and times only. Waiting entries, oldest first, plus the
-- entries this artist has claimed.
SELECT id, job_id, status, queued_at, claimed_at
FROM artist_queue
WHERE status = 'waiting' OR (status = 'claimed' AND claimed_by = $1)
ORDER BY queued_at, id
LIMIT 200
