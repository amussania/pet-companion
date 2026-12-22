UPDATE art_jobs
SET status = 'done', art_object_key = $2, art_content_type = $3, template = $4, template_source = $5, finished_at = $6
WHERE id = $1 AND status = 'running'
RETURNING id
