-- Invites the account sent or answered. The name and time of an answer only when it is their own.
SELECT i.id, i.circle_id, c.owner_account_id = $1 AS "sent_by_you!", i.created_at, i.expires_at,
       CASE WHEN i.accepted_by = $1 THEN i.display_name END AS display_name,
       CASE WHEN i.accepted_by = $1 THEN i.accepted_at END AS accepted_at
FROM family_invites i JOIN family_circles c ON c.id = i.circle_id
WHERE c.owner_account_id = $1 OR i.accepted_by = $1
ORDER BY i.created_at, i.id
