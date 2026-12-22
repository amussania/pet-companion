-- How many pets of this account have had a first painting, deleted ones included.
SELECT count(*) AS "n!" FROM studio_usage WHERE account_id = $1 AND kind = 'first_painting'
