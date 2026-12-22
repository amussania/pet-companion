-- Locks the job's queue entry (waiting for an artist's fix upload in progress) and returns the
-- key of the fix, if any.
SELECT fixed_art_object_key FROM artist_queue WHERE job_id = $1 FOR UPDATE
