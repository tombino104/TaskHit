-- Notifiche push (Web Push). Ogni iscrizione vive quanto la sessione che l'ha creata:
-- uscendo, cambiando password o con un account sospeso sparisce da sola.
DROP TABLE push_subscriptions;
CREATE TABLE push_subscriptions (
  id         TEXT PRIMARY KEY,
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  endpoint   TEXT NOT NULL UNIQUE,
  p256dh     TEXT NOT NULL,
  auth       TEXT NOT NULL,
  lang       TEXT NOT NULL DEFAULT 'it',
  created_at INTEGER NOT NULL,
  last_ok_at INTEGER
) STRICT;
CREATE INDEX push_subscriptions_user ON push_subscriptions(user_id);
CREATE INDEX push_subscriptions_session ON push_subscriptions(session_id);

-- Cosa vuole ricevere ognuno. Senza riga vale tutto acceso.
CREATE TABLE push_prefs (
  user_id   TEXT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  added     INTEGER NOT NULL DEFAULT 1 CHECK (added IN (0,1)),
  changed   INTEGER NOT NULL DEFAULT 1 CHECK (changed IN (0,1)),
  reminders INTEGER NOT NULL DEFAULT 1 CHECK (reminders IN (0,1)),
  proposals INTEGER NOT NULL DEFAULT 1 CHECK (proposals IN (0,1)),
  quiet     INTEGER NOT NULL DEFAULT 1 CHECK (quiet IN (0,1))
) STRICT;

-- Le voci dell'Inbox gia' presenti non vanno spedite.
ALTER TABLE inbox ADD COLUMN pushed_at INTEGER;
UPDATE inbox SET pushed_at = created_at;
CREATE INDEX inbox_to_push ON inbox(created_at) WHERE pushed_at IS NULL;

-- Un promemoria si manda una volta sola.
CREATE UNIQUE INDEX reminders_once ON reminders(event_id, user_id, fire_at);
