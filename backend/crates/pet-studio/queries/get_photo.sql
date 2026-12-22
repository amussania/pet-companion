-- The owner's photo. Another account's photo is simply not found.
SELECT id, pet_id, object_key, content_type, byte_size, uploaded_at
FROM photos
WHERE id = $1 AND account_id = $2
