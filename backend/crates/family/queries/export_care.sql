SELECT e.id, e.member_id, e.kind, e.at
FROM care_events e JOIN family_members m ON m.id = e.member_id
WHERE m.account_id = $1 ORDER BY e.at, e.id
