-- Creates an account. The age gate has already run; for a minor, $6 is a verified, unused consent.
INSERT INTO accounts (id, email, password_hash, age_band, adult_from, parental_consent_id, created_at)
VALUES ($1, $2, $3, $4, $5, $6, $7)
