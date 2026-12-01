-- Eventi pubblici con pubblicazione programmata: finche' `publish_at` c'e', li vedono solo i
-- rappresentanti del gruppo e nessuno riceve notizie. Alla pubblicazione torna vuoto.
ALTER TABLE events ADD COLUMN publish_at INTEGER;
CREATE INDEX events_to_publish ON events(publish_at) WHERE publish_at IS NOT NULL;
