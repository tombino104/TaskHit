-- Se una persona vuole le notifiche e' una sua scelta, non di un browser: sta nell'account.
ALTER TABLE push_prefs ADD COLUMN wanted INTEGER NOT NULL DEFAULT 0 CHECK (wanted IN (0,1));
INSERT OR IGNORE INTO push_prefs (user_id) SELECT DISTINCT user_id FROM push_subscriptions;
UPDATE push_prefs SET wanted = 1 WHERE user_id IN (SELECT user_id FROM push_subscriptions);
