-- One row per member of every circle the account is in. Names and circle ids only: no account id
-- or email of anyone else leaves the database.
SELECT c.id AS circle_id, c.pet_id, c.pet_mode, c.owner_account_id = $1 AS "you_own_it!",
       m.id AS member_id, m.display_name, m.account_id = $1 AS "is_you!",
       m.account_id = c.owner_account_id AS "owns_it!"
FROM family_members me
JOIN family_circles c ON c.id = me.circle_id
JOIN family_members m ON m.circle_id = c.id
WHERE me.account_id = $1
ORDER BY c.created_at, c.id, (m.account_id = c.owner_account_id) DESC, m.joined_at, m.id
