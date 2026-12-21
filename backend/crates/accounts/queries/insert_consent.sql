-- The consent record (rule 11): who gave it, how they were verified, when ($6).
-- Written only while request $2 is still open at $6, so a request that expired while the
-- identity check ran gets no consent. No row inserted means the request is no longer usable.
INSERT INTO parental_consents (id, request_id, parent_email, verification_method, verification_reference, given_at)
SELECT $1, r.id, $3, $4, $5, $6
FROM parental_consent_requests r
WHERE r.id = $2 AND r.expires_at > $6
