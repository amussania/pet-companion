DELETE FROM family_invites i USING family_circles c
WHERE i.id = $1 AND c.id = i.circle_id AND (c.owner_account_id = $2 OR i.accepted_by = $2)
