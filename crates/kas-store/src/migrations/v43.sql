CREATE TABLE settings_build_budget (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    bytes INTEGER NOT NULL
);
