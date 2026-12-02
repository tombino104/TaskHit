-- Orario settimanale della classe: una sola riga, scritta dai rappresentanti e letta da tutti.
CREATE TABLE timetable (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  data TEXT NOT NULL,
  updated_at INTEGER NOT NULL,
  updated_by TEXT
);
