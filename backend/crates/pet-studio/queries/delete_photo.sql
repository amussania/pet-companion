-- Deletes the owner's photo row; its paintings stay (art_jobs.photo_id is set to NULL).
DELETE FROM photos WHERE id = $1 AND account_id = $2 RETURNING object_key
