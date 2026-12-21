-- Locks the account row for deletion and returns its consent link, if any.
SELECT parental_consent_id FROM accounts WHERE id = $1 FOR UPDATE
