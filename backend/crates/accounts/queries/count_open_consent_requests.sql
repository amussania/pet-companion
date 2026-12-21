-- How many consent requests for parent email $1 are still open at $2.
SELECT count(*) AS "open!" FROM parental_consent_requests WHERE parent_email = $1 AND expires_at > $2
