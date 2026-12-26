-- Holds the account row against deletion until the transaction ends. No row: the account is gone.
SELECT id FROM accounts WHERE id = $1 FOR KEY SHARE
