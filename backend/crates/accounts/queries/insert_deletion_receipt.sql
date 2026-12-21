-- A receipt that a deletion happened. No account id or personal data.
INSERT INTO deletion_receipts (id, deleted_at) VALUES ($1, $2)
