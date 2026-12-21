-- Revokes every live session of an account (sign out everywhere).
UPDATE sessions SET revoked_at = $2 WHERE account_id = $1 AND revoked_at IS NULL
