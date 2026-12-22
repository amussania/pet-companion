-- Claims the oldest waiting entry. SKIP LOCKED: two artists claiming at once get different entries.
WITH next AS (
    SELECT id FROM artist_queue
    WHERE status = 'waiting'
    ORDER BY queued_at, id
    LIMIT 1
    FOR UPDATE SKIP LOCKED
)
UPDATE artist_queue q
SET status = 'claimed', claimed_by = $1, claimed_at = $2
FROM next
WHERE q.id = next.id
RETURNING q.id, q.job_id, q.status, q.queued_at, q.claimed_at
