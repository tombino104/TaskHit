-- Le notifiche restano qui finche' il servizio di notifiche non le prende: se non risponde si riprova.
CREATE TABLE push_outbox (
  id              INTEGER PRIMARY KEY,
  subscription_id TEXT NOT NULL REFERENCES push_subscriptions(id) ON DELETE CASCADE,
  title           TEXT NOT NULL,
  body            TEXT NOT NULL,
  url             TEXT NOT NULL,
  tag             TEXT NOT NULL,
  -- Quelle urgenti suonano anche di notte; le altre aspettano il mattino di chi non vuole essere disturbato.
  urgent          INTEGER NOT NULL DEFAULT 0 CHECK (urgent IN (0,1)),
  attempts        INTEGER NOT NULL DEFAULT 0,
  next_at         INTEGER NOT NULL,
  expires_at      INTEGER NOT NULL,
  UNIQUE (subscription_id, tag)
) STRICT;
CREATE INDEX push_outbox_due ON push_outbox(next_at);

-- Il nome con cui si entrava prima che qualcun altro lo correggesse: serve ad avvisare chi non lo sa.
ALTER TABLE users ADD COLUMN renamed_from TEXT;
