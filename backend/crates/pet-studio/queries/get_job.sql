-- The owner's job with its likeness check, if any. Another account's job is not found.
SELECT j.id, j.pet_id, j.photo_id, j.parent_job_id, j.kind, j.pet_mode, j.species, j.size_hint,
       j.tweaks, j.status, j.attempts, j.template, j.template_source, j.art_object_key,
       j.failure_code, j.owner_answer, j.adjustments, j.created_at, j.finished_at,
       q.status AS "likeness_status?", q.fixed_art_object_key AS "fixed_art_object_key?"
FROM art_jobs j
LEFT JOIN artist_queue q ON q.job_id = j.id
WHERE j.id = $1 AND j.account_id = $2
