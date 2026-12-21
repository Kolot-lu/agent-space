-- Repo-tagged module summaries and search chunks.
-- Existing module_summaries rows get the project's primary repo id: the repo
-- whose JSON `primary` flag is true, otherwise the first repo in `repos_json`.
-- Symbol and summary search chunks used keys without a repo id. Those derived
-- chunks and their vectors are removed; record and plan chunks stay. The next
-- refresh_index rewrites symbol chunks even when file blobs are unchanged
-- because the new keys `sym:<repo>:<blob>:<qualified>` are missing. Summary
-- chunks are rewritten on the next summary refresh as `sum:<repo>:<path>@<hash>`.

CREATE TABLE module_summaries_repo (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    repo_id TEXT NOT NULL,
    path TEXT NOT NULL,
    text TEXT NOT NULL,
    source_hash TEXT NOT NULL,
    generated_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, repo_id, path)
);

INSERT INTO module_summaries_repo (project_id, repo_id, path, text, source_hash, generated_at)
SELECT s.project_id,
       COALESCE(
         (SELECT json_extract(j.value, '$.id')
          FROM projects p, json_each(p.repos_json) AS j
          WHERE p.id = s.project_id
            AND json_extract(j.value, '$.primary') = 1
          LIMIT 1),
         (SELECT json_extract(p.repos_json, '$[0].id')
          FROM projects p
          WHERE p.id = s.project_id),
         ''
       ),
       s.path, s.text, s.source_hash, s.generated_at
FROM module_summaries s;

DROP TABLE module_summaries;
ALTER TABLE module_summaries_repo RENAME TO module_summaries;

ALTER TABLE search_chunks ADD COLUMN repo_id TEXT;

DELETE FROM vector_keys
 WHERE chunk_key LIKE 'sym:%' OR chunk_key LIKE 'sum:%';

DELETE FROM search_chunks
 WHERE key LIKE 'sym:%' OR key LIKE 'sum:%';
