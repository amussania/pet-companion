-- Removes a consent request whose email could not be sent (nothing else refers to it yet).
DELETE FROM parental_consent_requests WHERE id = $1
