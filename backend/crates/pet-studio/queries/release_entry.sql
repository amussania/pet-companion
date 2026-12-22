UPDATE artist_queue SET status = 'waiting', claimed_by = NULL, claimed_at = NULL WHERE id = $1
