-- Deletes a consent record by deleting its request (the consent row cascades).
DELETE FROM parental_consent_requests
WHERE id = (SELECT request_id FROM parental_consents WHERE id = $1)
