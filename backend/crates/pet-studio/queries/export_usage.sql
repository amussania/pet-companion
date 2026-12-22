SELECT id, pet_id, kind, job_id, at FROM studio_usage WHERE account_id = $1 ORDER BY at, id
