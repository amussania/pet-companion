-- Export: every session of the account. Token hashes are not exported.
SELECT id, created_at, expires_at, revoked_at
FROM sessions
WHERE account_id = $1
ORDER BY created_at, id
