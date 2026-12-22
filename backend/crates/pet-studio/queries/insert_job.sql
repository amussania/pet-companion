INSERT INTO art_jobs (id, account_id, pet_id, photo_id, parent_job_id, kind, pet_mode, species, size_hint, tweaks, status, created_at)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'queued', $11)
