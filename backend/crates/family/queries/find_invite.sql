-- An invite that can still be answered, and the name its circle's owner goes by.
SELECT i.circle_id, i.expires_at, m.display_name AS from_name
FROM family_invites i
JOIN family_circles c ON c.id = i.circle_id
JOIN family_members m ON m.circle_id = c.id AND m.account_id = c.owner_account_id
WHERE i.code_hash = $1 AND i.accepted_by IS NULL AND i.expires_at > $2
