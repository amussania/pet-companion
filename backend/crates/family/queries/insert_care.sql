-- Adds nothing when this id was already sent, or when the person has $6 lines since $5. Two
-- requests at the same moment could pass the count by one, which does no harm.
INSERT INTO care_events (member_id, id, kind, at)
SELECT $1, $2, $3, $4
WHERE (SELECT count(*) FROM care_events WHERE member_id = $1 AND at > $5) < $6::bigint
ON CONFLICT (member_id, id) DO NOTHING
