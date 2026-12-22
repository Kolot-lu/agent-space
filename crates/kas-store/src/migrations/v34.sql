-- Forge connection and options per project; NULL means not connected.
ALTER TABLE projects ADD COLUMN forge_json TEXT;
