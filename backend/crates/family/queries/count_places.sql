-- Places in use: people in the circle and invites that could still let someone in.
SELECT (SELECT count(*) FROM family_members WHERE circle_id = $1)
     + (SELECT count(*) FROM family_invites WHERE circle_id = $1 AND expires_at > $2) AS "n!"
