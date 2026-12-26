SELECT id, pet_id, pet_mode, created_at FROM family_circles WHERE owner_account_id = $1 ORDER BY created_at, id
