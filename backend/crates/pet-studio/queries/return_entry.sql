UPDATE artist_queue SET status = 'returned', returned_at = $2 WHERE id = $1
