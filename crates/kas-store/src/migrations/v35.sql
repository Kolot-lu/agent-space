-- Which notification kinds notify, one row per kind the user ever switched.
CREATE TABLE settings_notify (
    kind TEXT PRIMARY KEY NOT NULL,
    enabled INTEGER NOT NULL
);
