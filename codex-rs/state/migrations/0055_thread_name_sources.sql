CREATE TABLE IF NOT EXISTS thread_name_sources (
    thread_id TEXT PRIMARY KEY NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('manual', 'initial_auto', 'model_auto'))
);
