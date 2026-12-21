-- Finds a live session: matching token hash, not revoked, not expired at $2.
SELECT id, account_id
FROM sessions
WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > $2
