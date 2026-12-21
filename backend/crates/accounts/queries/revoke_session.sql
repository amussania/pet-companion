-- Revokes one session (sign out).
UPDATE sessions SET revoked_at = $2 WHERE id = $1 AND revoked_at IS NULL
