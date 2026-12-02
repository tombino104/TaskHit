-- Un rappresentante che espelle ha bisogno dell'approvazione degli altri rappresentanti della classe.
CREATE TABLE expulsion_requests (
  id TEXT PRIMARY KEY,
  user_id TEXT NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
  requested_by TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  reason TEXT,
  tags TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE expulsion_approvals (
  request_id TEXT NOT NULL REFERENCES expulsion_requests(id) ON DELETE CASCADE,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  PRIMARY KEY (request_id, user_id)
) STRICT;
-- Le classi da cui una persona e' stata espulsa: servono a rimetterla dentro se l'espulsione viene annullata.
CREATE TABLE expelled_from (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  PRIMARY KEY (user_id, group_id)
) STRICT;
