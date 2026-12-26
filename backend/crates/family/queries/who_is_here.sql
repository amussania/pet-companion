-- Whether the account, or the name, already has a place in the circle or is waiting for one.
SELECT (EXISTS (SELECT 1 FROM family_members WHERE circle_id = $1 AND account_id = $2)
        OR EXISTS (SELECT 1 FROM family_invites WHERE circle_id = $1 AND accepted_by = $2 AND expires_at > $4)) AS "already_in!",
       (EXISTS (SELECT 1 FROM family_members WHERE circle_id = $1 AND lower(display_name) = lower($3::text))
        OR EXISTS (SELECT 1 FROM family_invites WHERE circle_id = $1 AND lower(display_name) = lower($3::text) AND expires_at > $4)) AS "name_taken!"
