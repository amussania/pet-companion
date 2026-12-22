-- Locks the owner's job for the tweak step or the likeness opt-in.
SELECT id, pet_id, photo_id, pet_mode, species, size_hint, tweaks, status, owner_answer
FROM art_jobs
WHERE id = $1 AND account_id = $2
FOR UPDATE
