-- Removes expired consent requests (and any unused consent on them) that no account uses,
-- so a parent email is not kept once it has no purpose.
-- QC-NOTE: a sign-up landing on an expired request mid-purge makes this run fail (integrity
-- holds); the next hourly run retries. Batch with SKIP LOCKED if that ever shows up in logs.
DELETE FROM parental_consent_requests r
WHERE r.expires_at <= $1
  AND NOT EXISTS (
    SELECT 1 FROM parental_consents c
    JOIN accounts a ON a.parental_consent_id = c.id
    WHERE c.request_id = r.id
  )
