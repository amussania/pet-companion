SELECT i.circle_id, i.accepted_by AS "accepted_by!"
FROM family_invites i JOIN family_circles c ON c.id = i.circle_id
WHERE i.id = $1 AND c.owner_account_id = $2 AND i.accepted_by IS NOT NULL AND i.expires_at > $3
