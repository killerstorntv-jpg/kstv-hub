-- Reset migration 12 to fix the hash mismatch issue
DELETE FROM _sqlx_migrations WHERE version = 12;
