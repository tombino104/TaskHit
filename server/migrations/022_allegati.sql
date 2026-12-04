-- Allegati delle note e collegamenti tra appunti ed eventi.

-- I byte stanno su disco, ognuno cifrato con una chiave sua che sta qui. Il nome e il tipo stanno nel
-- testo della nota: per il server un file e' solo un identificativo.
CREATE TABLE files (
  id           TEXT PRIMARY KEY,
  owner_id     TEXT REFERENCES users(id) ON DELETE SET NULL,
  -- Il gruppo le cui note possono usarlo; assente per le note personali (arrivano gia' cifrati).
  group_id     TEXT REFERENCES groups(id) ON DELETE CASCADE,
  size         INTEGER NOT NULL,
  key          BLOB NOT NULL,
  created_at   INTEGER NOT NULL,
  -- Da quando nessuna nota lo usa piu'.
  unused_since INTEGER
) STRICT;
CREATE INDEX files_owner ON files(owner_id);

-- Quali allegati usa una nota personale: il testo e' cifrato, quindi lo dice il dispositivo.
ALTER TABLE personal_notes ADD COLUMN files TEXT NOT NULL DEFAULT '';

-- Una nota, una cartella o la cartella di una materia collegata a un evento.
CREATE TABLE event_notes (
  id           TEXT PRIMARY KEY,
  event_id     TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
  -- Il gruppo degli appunti collegati.
  group_id     TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  note_id      TEXT REFERENCES class_notes(id) ON DELETE CASCADE,
  folder_id    TEXT REFERENCES note_folders(id) ON DELETE CASCADE,
  tag_id       TEXT REFERENCES tags(id) ON DELETE CASCADE,
  requested_by TEXT REFERENCES users(id) ON DELETE SET NULL,
  -- Chiesto da chi non puo' collegare da se'.
  pending      INTEGER NOT NULL CHECK (pending IN (0,1)),
  created_at   INTEGER NOT NULL,
  CHECK ((note_id IS NOT NULL) + (folder_id IS NOT NULL) + (tag_id IS NOT NULL) = 1)
) STRICT;
CREATE INDEX event_notes_event ON event_notes(event_id);
