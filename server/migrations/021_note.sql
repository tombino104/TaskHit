-- Note della classe (in chiaro, con approvazione) e note personali (cifrate dal dispositivo).

-- Sottocartelle delle materie. La cartella di una materia non e' una riga: esiste perche' esiste la materia.
CREATE TABLE note_folders (
  id         TEXT PRIMARY KEY,
  group_id   TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  tag_id     TEXT REFERENCES tags(id) ON DELETE SET NULL,
  parent_id  TEXT REFERENCES note_folders(id) ON DELETE SET NULL,
  name       TEXT NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE class_notes (
  id         TEXT PRIMARY KEY,
  group_id   TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  author_id  TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  -- Quello che legge la classe. Finche' la nota non e' approvata `published` e' 0.
  tag_id     TEXT REFERENCES tags(id) ON DELETE SET NULL,
  folder_id  TEXT REFERENCES note_folders(id) ON DELETE SET NULL,
  title      TEXT NOT NULL,
  body       TEXT NOT NULL,
  published  INTEGER NOT NULL CHECK (published IN (0,1)),
  -- La versione in attesa: assente se non c'e' niente da decidere ne' da correggere.
  draft      TEXT,                        -- JSON {title, body, tag_id, folder_id}
  draft_status  TEXT CHECK (draft_status IN ('pending','changes')),
  draft_comment TEXT,
  rev        INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  updated_by TEXT REFERENCES users(id) ON DELETE SET NULL,
  CHECK ((draft IS NULL) = (draft_status IS NULL))
) STRICT;
CREATE INDEX class_notes_group ON class_notes(group_id);

-- Il server vede solo un blob: titolo, testo, cartella e materia stanno dentro.
CREATE TABLE personal_notes (
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  id         TEXT NOT NULL,
  payload    TEXT NOT NULL,
  rev        INTEGER NOT NULL DEFAULT 1,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, id)
) STRICT;

-- L'Inbox accetta anche il tipo 'note': per cambiare il vincolo la tabella si ricrea.
CREATE TABLE inbox_new (
  id         TEXT PRIMARY KEY,
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  kind       TEXT NOT NULL CHECK (kind IN ('added','modified','deleted','proposal','decision','announcement','note')),
  event_id   TEXT,
  actor_id   TEXT REFERENCES users(id) ON DELETE SET NULL,
  diff       TEXT,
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
