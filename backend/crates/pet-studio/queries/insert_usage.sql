-- Records a job against the painting limits (studio_usage), in the transaction that creates it.
INSERT INTO studio_usage (id, account_id, pet_id, kind, job_id, at) VALUES ($1, $2, $3, $4, $5, $6)
