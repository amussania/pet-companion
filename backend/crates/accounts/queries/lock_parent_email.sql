-- Serialises consent requests for one parent email ($1) until the transaction ends, so the
-- open-request cap below cannot be raced past.
SELECT 1 AS "locked!" FROM (SELECT pg_advisory_xact_lock(hashtextextended($1, 0))) AS l
