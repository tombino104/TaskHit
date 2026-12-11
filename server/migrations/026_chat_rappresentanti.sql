-- Chat dei rappresentanti: una per classe, la leggono e la scrivono solo i suoi rappresentanti.
-- Solo testo. Come gli annunci sta in chiaro nel database (cifrato su disco con SQLCipher).
CREATE TABLE rep_chat_messages (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  group_id   TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  author_id  TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  -- Le persone menzionate sono scritte come @{id}: il nome mostrato e' sempre quello attuale.
  body       TEXT NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX rep_chat_group ON rep_chat_messages(group_id, id);

-- Fin dove ciascuno ha letto: serve a contare i messaggi nuovi.
CREATE TABLE rep_chat_reads (
  user_id  TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  last_id  INTEGER NOT NULL,
  PRIMARY KEY (user_id, group_id)
) STRICT;

ALTER TABLE push_prefs ADD COLUMN chat INTEGER NOT NULL DEFAULT 1 CHECK (chat IN (0,1));
