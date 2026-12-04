-- Quali tipi pesano nel grafico della settimana: rientri, stage, vacanze e «Altro» non sono carico di studio.
ALTER TABLE labels ADD COLUMN in_chart INTEGER NOT NULL DEFAULT 1 CHECK (in_chart IN (0,1));
UPDATE labels SET in_chart = 0 WHERE days_off = 1 OR name = 'Altro' OR name LIKE 'Rientro%' OR name LIKE 'Stage%';

-- Le date di un evento ricorrente sono eventi come gli altri, legati dalla stessa serie.
-- Per i privati la serie sta dentro il contenuto cifrato.
ALTER TABLE events ADD COLUMN series_id TEXT;
CREATE INDEX events_series ON events(series_id) WHERE series_id IS NOT NULL;
