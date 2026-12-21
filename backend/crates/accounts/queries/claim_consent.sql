-- A verified consent the child may use: claim secret matches, request not expired at $3,
-- and no account has used it. The UNIQUE accounts.parental_consent_id is what guarantees one
-- account per consent; the row lock only makes a second, parallel sign-up wait for the first.
SELECT c.id
FROM parental_consents c
JOIN parental_consent_requests r ON r.id = c.request_id
WHERE r.id = $1
  AND r.claim_secret_hash = $2
  AND r.expires_at > $3
  AND NOT EXISTS (SELECT 1 FROM accounts a WHERE a.parental_consent_id = c.id)
FOR UPDATE OF c
