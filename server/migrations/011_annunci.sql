-- Annunci dei rappresentanti alla classe, con menzioni. Compaiono nell'Inbox.
CREATE TABLE announcements (
  id         TEXT PRIMARY KEY,
  group_id   TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  author_id  TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  -- Le persone menzionate sono scritte come @{id}: il nome mostrato e' sempre quello attuale.
  body       TEXT NOT NULL,
  important  INTEGER NOT NULL DEFAULT 0 CHECK (important IN (0,1)),
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX announcements_group ON announcements(group_id, created_at DESC);

CREATE TABLE announcement_mentions (
  announcement_id TEXT NOT NULL REFERENCES announcements(id) ON DELETE CASCADE,
  user_id         TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  PRIMARY KEY (announcement_id, user_id)
) STRICT;

-- L'Inbox accetta anche il tipo 'announcement': per cambiare il vincolo la tabella si ricrea.
CREATE TABLE inbox_new (
  id         TEXT PRIMARY KEY,
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind       TEXT NOT NULL CHECK (kind IN ('added','modified','deleted','proposal','decision','announcement')),
  event_id   TEXT,
  actor_id   TEXT REFERENCES users(id) ON DELETE SET NULL,
  diff       TEXT,                         -- JSON: dati pubblici dell'evento, o l'id dell'annuncio
  created_at INTEGER NOT NULL,
  read_at    INTEGER,
  pushed_at  INTEGER
) STRICT;
INSERT INTO inbox_new (rowid, id, user_id, kind, event_id, actor_id, diff, created_at, read_at, pushed_at)
SELECT rowid, id, user_id, kind, event_id, actor_id, diff, created_at, read_at, pushed_at FROM inbox;
DROP TABLE inbox;
ALTER TABLE inbox_new RENAME TO inbox;
CREATE INDEX inbox_user ON inbox(user_id, created_at DESC);
CREATE INDEX inbox_to_push ON inbox(created_at) WHERE pushed_at IS NULL;

ALTER TABLE push_prefs ADD COLUMN announcements INTEGER NOT NULL DEFAULT 1 CHECK (announcements IN (0,1));
