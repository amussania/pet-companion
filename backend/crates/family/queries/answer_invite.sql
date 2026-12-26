UPDATE family_invites SET accepted_by = $2, display_name = $3, accepted_at = $4, expires_at = $5
WHERE code_hash = $1 AND accepted_by IS NULL AND expires_at > $4
RETURNING id
