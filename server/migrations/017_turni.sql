-- Plugin a livelli: l'admin li mette a disposizione, i rappresentanti li accendono nella loro classe.
-- Con scope 'class' la colonna user_id contiene l'id della classe.
CREATE TABLE plugin_state_new (
  plugin_id TEXT NOT NULL,
  scope     TEXT NOT NULL CHECK (scope IN ('instance','class','user')),
  user_id   TEXT NOT NULL DEFAULT '',      -- '' per l'impostazione di istanza
  enabled   INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
  settings  TEXT,
  PRIMARY KEY (plugin_id, scope, user_id)
) STRICT;
INSERT INTO plugin_state_new SELECT * FROM plugin_state;
DROP TABLE plugin_state;
ALTER TABLE plugin_state_new RENAME TO plugin_state;

-- Interrogazioni a turno: un giro raccoglie piu' date, ognuna e' un evento con i suoi posti.
CREATE TABLE turn_rounds (
  id          TEXT PRIMARY KEY,
  group_id    TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  closes_at   INTEGER,
  created_at  INTEGER NOT NULL,
  reminded_at INTEGER
) STRICT;

CREATE TABLE turn_slots (
  event_id TEXT PRIMARY KEY REFERENCES events(id) ON DELETE CASCADE,
  round_id TEXT NOT NULL REFERENCES turn_rounds(id) ON DELETE CASCADE,
  seats    INTEGER NOT NULL CHECK (seats BETWEEN 1 AND 40)
) STRICT;
CREATE INDEX turn_slots_round ON turn_slots(round_id);

-- Una persona sta in una sola data per giro.
CREATE TABLE turn_bookings (
  round_id TEXT NOT NULL REFERENCES turn_rounds(id) ON DELETE CASCADE,
  user_id  TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  event_id TEXT NOT NULL REFERENCES turn_slots(event_id) ON DELETE CASCADE,
  at       INTEGER NOT NULL,
  PRIMARY KEY (round_id, user_id)
) STRICT;
CREATE INDEX turn_bookings_event ON turn_bookings(event_id);
