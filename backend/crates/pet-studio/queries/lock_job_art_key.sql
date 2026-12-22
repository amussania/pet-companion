-- Locks the owner's job for deletion and returns its painting's key.
SELECT art_object_key AS "art_object_key?" FROM art_jobs WHERE id = $1 AND account_id = $2 FOR UPDATE
