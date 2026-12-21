-- A correct password clears the failure count and any lock. No row means the account is gone.
UPDATE accounts SET failed_logins = 0, locked_until = NULL WHERE id = $1
