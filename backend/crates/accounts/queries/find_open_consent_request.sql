-- An open consent request for the parent link: token matches, not expired at $3, no consent yet.
-- Not locked: the identity check runs outside any transaction, and the UNIQUE request_id on
-- parental_consents decides a race between two consents for one request.
SELECT r.id, r.parent_email
FROM parental_consent_requests r
WHERE r.id = $1
  AND r.email_token_hash = $2
  AND r.expires_at > $3
  AND NOT EXISTS (SELECT 1 FROM parental_consents c WHERE c.request_id = r.id)
