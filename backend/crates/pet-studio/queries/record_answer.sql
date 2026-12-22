UPDATE art_jobs SET owner_answer = $3, adjustments = $4, answered_at = $5
WHERE id = $1 AND account_id = $2
