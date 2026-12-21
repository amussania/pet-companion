-- Opens a parental consent request. Holds the parent contact only, nothing about the child.
INSERT INTO parental_consent_requests (id, parent_email, email_token_hash, claim_secret_hash, created_at, expires_at)
VALUES ($1, $2, $3, $4, $5, $6)
