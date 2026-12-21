-- Export: the parental consent record behind a minor account, with its request.
SELECT c.id, c.request_id, c.parent_email, c.verification_method, c.verification_reference, c.given_at,
       r.created_at AS requested_at, r.expires_at AS request_expires_at
FROM accounts a
JOIN parental_consents c ON c.id = a.parental_consent_id
JOIN parental_consent_requests r ON r.id = c.request_id
WHERE a.id = $1
