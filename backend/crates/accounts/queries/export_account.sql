-- Export: the account row. Every column except the password hash (see own_data.rs).
SELECT id, email, age_band, adult_from, parental_consent_id, failed_logins, locked_until, created_at
FROM accounts
WHERE id = $1
