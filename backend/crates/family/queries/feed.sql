SELECT m.display_name, e.kind, e.at
FROM care_events e JOIN family_members m ON m.id = e.member_id
WHERE m.circle_id = $1 AND e.at > $2
ORDER BY e.at DESC, e.id
LIMIT $3
