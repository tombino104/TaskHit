-- Recupero della password. `recovery_proof` e' lo SHA-256 di una prova calcolata dalla chiave dei dati:
-- chi apre la chiave dei dati con la chiave di recupero puo' dimostrarlo senza consegnarla al server.
ALTER TABLE users ADD COLUMN recovery_proof TEXT;
-- Codice dell'admin per chi ha perso password e chiave: vale una volta sola e scade.
ALTER TABLE users ADD COLUMN reset_code_hash TEXT;
ALTER TABLE users ADD COLUMN reset_expires INTEGER;
