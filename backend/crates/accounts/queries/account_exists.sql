-- Whether account $1 still exists (tells a locked account apart from a deleted one).
SELECT EXISTS (SELECT 1 FROM accounts WHERE id = $1) AS "exists!"
