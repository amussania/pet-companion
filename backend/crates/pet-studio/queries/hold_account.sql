-- Holds the account row against deletion (account deletion takes FOR UPDATE) until the
-- transaction ends. No row: the account is gone.
SELECT id FROM accounts WHERE id = $1 FOR KEY SHARE
