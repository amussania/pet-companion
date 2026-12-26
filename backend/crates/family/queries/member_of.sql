SELECT m.id AS member_id, c.pet_mode
FROM family_members m JOIN family_circles c ON c.id = m.circle_id
WHERE m.circle_id = $1 AND m.account_id = $2
