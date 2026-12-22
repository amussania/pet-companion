-- Only what the artist needs for the check: the painting, its photo and the fixed choices.
-- No account email, pet name, mode, memories or anything from other jobs.
SELECT j.species, j.size_hint, j.template, j.tweaks, j.adjustments, j.art_object_key,
       p.object_key AS "photo_object_key?"
FROM art_jobs j
LEFT JOIN photos p ON p.id = j.photo_id
WHERE j.id = $1
