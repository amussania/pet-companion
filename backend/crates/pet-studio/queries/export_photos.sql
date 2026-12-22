SELECT id, pet_id, object_key, content_type, byte_size, uploaded_at
FROM photos WHERE account_id = $1 ORDER BY uploaded_at, id
