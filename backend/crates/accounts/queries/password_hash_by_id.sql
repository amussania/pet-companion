-- Password hash for re-checking the password before a sensitive action.
SELECT password_hash FROM accounts WHERE id = $1
