-- Stores a new session. Only the SHA-256 of the bearer token is kept.
INSERT INTO sessions (id, account_id, token_hash, created_at, expires_at)
VALUES ($1, $2, $3, $4, $5)
