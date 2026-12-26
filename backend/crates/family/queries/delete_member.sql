-- The member themself, or the circle's owner; never the owner's own row.
DELETE FROM family_members m USING family_circles c
WHERE m.id = $1 AND c.id = m.circle_id AND m.account_id <> c.owner_account_id
  AND (m.account_id = $2 OR c.owner_account_id = $2)
