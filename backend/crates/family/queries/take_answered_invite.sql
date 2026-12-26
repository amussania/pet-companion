DELETE FROM family_invites WHERE id = $1 AND accepted_by IS NOT NULL
RETURNING display_name AS "display_name!", accepted_at AS "accepted_at!"
