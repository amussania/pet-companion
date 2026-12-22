-- Deletes the owner's job; its likeness queue entry and audit lines go with it (CASCADE), and
-- later repaints keep their own paintings (parent_job_id is set to NULL).
DELETE FROM art_jobs WHERE id = $1 AND account_id = $2
