-- Looks up the account for a sign-in attempt by normalised email.
SELECT id, password_hash
FROM accounts
WHERE email = $1
