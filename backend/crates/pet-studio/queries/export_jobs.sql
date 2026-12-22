-- Every column of the account's jobs.
SELECT id, pet_id, photo_id, parent_job_id, kind, pet_mode, species, size_hint, tweaks, status,
       attempts, template, template_source, art_object_key, art_content_type, failure_code,
       owner_answer, adjustments, answered_at, created_at, started_at, finished_at
FROM art_jobs WHERE account_id = $1 ORDER BY created_at, id
