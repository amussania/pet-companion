SELECT i.circle_id, i.id, i.display_name, i.expires_at
FROM family_invites i JOIN family_circles c ON c.id = i.circle_id
WHERE c.owner_account_id = $1 AND i.expires_at > $2
ORDER BY i.created_at, i.id
