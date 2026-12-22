-- Secret JSON payloads gain optional `source`. Secret-use payloads gain `task` and `outcome`.
-- Older rows omit those keys; serde defaults apply. Backfill keeps fixtures explicit.
UPDATE secrets
SET payload = json_set(payload, '$.source', json('null'))
WHERE json_extract(payload, '$.source') IS NULL;

UPDATE secret_uses
SET payload = json_set(
    json_set(payload, '$.task', json('null')),
    '$.outcome', 'injected'
)
WHERE json_extract(payload, '$.outcome') IS NULL;

CREATE INDEX IF NOT EXISTS secret_uses_project_secret ON secret_uses (project_id, secret_id);
