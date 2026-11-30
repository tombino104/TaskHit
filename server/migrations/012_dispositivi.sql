-- Il dispositivo di ogni accesso, come lo descrive l'app (JSON), e le scelte che seguono la persona.
ALTER TABLE sessions ADD COLUMN device TEXT;
ALTER TABLE users ADD COLUMN settings TEXT;
