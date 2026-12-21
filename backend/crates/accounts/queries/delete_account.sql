-- Deletes the account; sessions go with it (ON DELETE CASCADE).
DELETE FROM accounts WHERE id = $1
