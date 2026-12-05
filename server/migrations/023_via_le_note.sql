-- La sezione Note e' stata tolta: spariscono note, cartelle, allegati e collegamenti agli eventi.
-- Le migrazioni 021 e 022 restano nell'elenco: la versione dello schema deve continuare ad avanzare.
DROP TABLE event_notes;
DROP TABLE files;
DROP TABLE personal_notes;
DROP TABLE class_notes;
DROP TABLE note_folders;
DELETE FROM inbox WHERE kind = 'note';
