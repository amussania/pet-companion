-- Reserves one password attempt for account $1 before Argon2 runs, so parallel guesses cannot
-- slip past the limit: the attempt counts as failed until a correct password resets the count.
-- Refused (no row) while the account is locked. The $2-th attempt in a row locks it until $3.
-- After a lock has run out the count starts again at 1. $4 is now.
UPDATE accounts
SET failed_logins = CASE WHEN locked_until IS NOT NULL THEN 1 ELSE failed_logins + 1 END,
    locked_until = CASE
        WHEN (CASE WHEN locked_until IS NOT NULL THEN 1 ELSE failed_logins + 1 END) >= $2::int THEN $3::timestamptz
        ELSE NULL
    END
WHERE id = $1 AND (locked_until IS NULL OR locked_until <= $4::timestamptz)
RETURNING id
