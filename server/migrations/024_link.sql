-- Collegamenti a risorse esterne degli eventi pubblici: un elenco JSON di {url, name}.
-- Quelli degli eventi privati stanno dentro il contenuto cifrato.
ALTER TABLE events ADD COLUMN links TEXT NOT NULL DEFAULT '[]';
