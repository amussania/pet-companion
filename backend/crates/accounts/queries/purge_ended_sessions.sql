-- Removes sessions that can never work again: expired, or revoked, before $1.
DELETE FROM sessions WHERE expires_at <= $1 OR revoked_at <= $1
