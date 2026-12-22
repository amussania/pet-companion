-- Serialises pet-studio writes for one account until the transaction ends (limits are counted
-- and written without a race). The key is namespaced so it cannot collide with other modules.
SELECT true AS "locked!" FROM pg_advisory_xact_lock(hashtextextended('pet-studio:' || $1::uuid::text, 0))
