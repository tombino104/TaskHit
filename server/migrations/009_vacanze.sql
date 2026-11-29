-- Tipi che occupano giorni interi, quando non si possono mettere verifiche (vacanze, ponti, stage).
ALTER TABLE labels ADD COLUMN days_off INTEGER NOT NULL DEFAULT 0 CHECK (days_off IN (0,1));
-- «FSL» c'era gia': prende il nome per esteso e tiene i suoi eventi.
UPDATE labels SET name = 'Stage FSL' WHERE name = 'FSL' AND NOT EXISTS (SELECT 1 FROM labels WHERE name = 'Stage FSL');
INSERT OR IGNORE INTO labels (id, name, sort) VALUES
  (lower(hex(randomblob(16))), 'Stage FSL', 6),
  (lower(hex(randomblob(16))), 'Vacanze', 8);
UPDATE labels SET days_off = 1, hidden = 0 WHERE name IN ('Stage FSL', 'Vacanze');
