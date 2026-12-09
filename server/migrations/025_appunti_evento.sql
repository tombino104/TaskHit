-- Appunti personali su un evento: li vede solo chi li scrive. Il testo e' cifrato sul dispositivo
-- con la chiave della persona; il server conserva soltanto il contenuto cifrato.
CREATE TABLE event_appunti (
  user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  event_id   TEXT NOT NULL REFERENCES events(id) ON DELETE CASCADE,
  payload    TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, event_id)
);
