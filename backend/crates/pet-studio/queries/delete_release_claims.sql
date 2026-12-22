-- An artist who deletes their account gives their open claims back to the queue; returned
-- checks keep the fix but no longer point at them.
UPDATE artist_queue
SET claimed_by = NULL,
    claimed_at = CASE WHEN status = 'claimed' THEN NULL ELSE claimed_at END,
    status = CASE WHEN status = 'claimed' THEN 'waiting' ELSE status END
WHERE claimed_by = $1
