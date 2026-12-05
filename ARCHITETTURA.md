# TaskHit — Architettura

Stato del documento: **fase 3 (calendario e interfaccia)**. Dice cosa è stato deciso, cosa è già implementato e verificato, cosa è ancora da fare e cosa non è stato possibile verificare. Non è una consulenza legale o di sicurezza professionale.

## 1. Decisioni

| Tema | Scelta | Perché |
|---|---|---|
| Server | Rust, Axum 0.8, Tokio | Un solo binario piccolo (3,5 MiB senza cifratura del database, 7,9 MiB con SQLCipher), poca RAM, nessun runtime da installare. |
| Database | SQLite (WAL, tabelle `STRICT`), accesso serializzato con un solo `Connection` | Un file solo, backup semplici, più che sufficiente per qualche decina di utenti. Le scritture sono brevi. |
| Cifratura a riposo | SQLCipher, attivo con `--features sqlcipher` (usato nell'immagine Docker) | Il file del database non è leggibile senza la chiave. Vedi i limiti in §3. |
| Client | PWA: Svelte 5 + Vite + TypeScript | Una sola base di codice per PC e telefono, installabile, offline con service worker. Niente app store. |
| Sicurezza dati | **Ibrido** | Eventi/profili **privati** cifrati sul dispositivo (il server vede solo blob). Eventi **pubblici** in chiaro sul server, perché devono essere condivisi, filtrati e notificati. |
| Accesso | Argon2id nel browser → chiave di autenticazione; il server ne salva l'hash Argon2id | La password non arriva mai al server. |
| Sync | Registro `changes` con cursore, revisione per evento, coda delle modifiche offline | Vedi §5. |
| Pacchetto | Immagine Docker multi-arch + store Umbrel personale | Vedi §9. |
| Licenza | PolyForm Noncommercial 1.0.0 | Uso personale/scolastico consentito, uso commerciale e rivendita no. Vedi §11. |

## 2. Struttura

```
Browser (PWA)  ──HTTPS──►  Cloudflare Tunnel  ──►  Umbrel app  ──►  taskhit-server (Rust)
 │  Argon2id, HKDF, AES-GCM                                          │  Axum + tower layers
 │  IndexedDB (cache offline)                                        │  SQLite/SQLCipher in /data
 └─ service worker                                                   └─ /data/{taskhit.db, secrets/, themes/, languages/, backups/, allegati/}
```

Il server serve sia le API (`/api/*`) sia i file della PWA. I percorsi senza estensione ricadono su `index.html`; un file mancante (`/assets/x.js`) risponde 404.

Livelli applicati a ogni richiesta, dall'esterno all'interno: limite per IP e load shedding (503 oltre `max_in_flight`) → tracciamento → compressione → intestazioni di cache → timeout (più lungo, 10 minuti, per allegati e caricamento dei backup) → limite del corpo → controllo dell'origine (CSRF) → route. Intestazioni di sicurezza su tutte le risposte (CSP restrittiva, con `'wasm-unsafe-eval'` per il solo Argon2id in WebAssembly, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, HSTS con HTTPS).

## 3. Modello di sicurezza

### Chiavi

```
password ──Argon2id(salt casuale, m=64 MiB, t=3, p=1)──► master (32 B)
master ──HKDF "th-auth"──► auth_key   → al server (che salva Argon2id(auth_key))
master ──HKDF "th-enc" ──► wrap_key   → resta nel browser
DEK  (32 B casuali)  ──AES-256-GCM(wrap_key)──► wrapped_key  → al server (60 byte: IV 12 + 32 + tag 16)
DEK  ──AES-256-GCM(chiave di recupero)──► recovery_wrapped_key  → al server
```

- Gli eventi privati e il profilo sono cifrati con la DEK (AES-256-GCM, IV casuale, dato aggiuntivo = contesto, p.es. `event:42`, così un blob spostato altrove non si decifra).
- Cambiare password = ri-avvolgere la DEK, senza ricifrare i dati. Serve la password attuale; le altre sessioni si chiudono.
- **Password dimenticata, con la chiave di recupero**: il client scarica `recovery_wrapped_key` (per i nomi inesistenti ne arriva uno finto e stabile), apre la DEK e invia le chiavi nuove con una prova, HKDF(DEK, "th-recovery-proof"). Il server ne conserva solo lo SHA-256. Gli account nati prima della 0.9 la registrano al primo accesso o sblocco. I dati privati restano.
- **Persa anche la chiave**: l'admin genera un codice (24 ore, un solo uso) e la persona sceglie una password nuova. Nasce una DEK nuova: eventi privati e profilo cifrato vengono cancellati. L'admin può quindi prendere il posto di un account, ma non leggerne i dati privati. Non può farlo per se stesso.
- La chiave di recupero (160 bit, base32) è mostrata una volta sola alla creazione dell'account (admin o iscrizione con invito) e non è conservata dal server.
- La password serve solo per accedere. La DEK resta sul dispositivo in IndexedDB come `CryptoKey` **non esportabile** (`web/src/lib/chiave-dispositivo.ts`), così dopo un riavvio gli eventi privati sono già leggibili; si cancella con «Esci» o quando la sessione finisce. Se il browser non lo permette, la DEK sta solo in memoria e l'app chiede di sbloccare.
- Il parametro KDF è dichiarato dal server (`/api/setup/status`, `/api/auth/prelogin`) così si può rafforzare in futuro.

### Sessione e abuso

- Cookie `__Host-th_session`: `HttpOnly`, `Secure`, `SameSite=Strict`. Sul server si salva solo lo SHA-256 del token.
- Controllo `Origin` / `Sec-Fetch-Site` sulle scritture; con `public_url` impostato vale solo quell'origine.
- Limiti: richieste per IP, tentativi di login per IP e **per nome utente** (blocca anche la password giusta durante la pausa), calcoli Argon2 in parallelo limitati (`max_parallel_hashes`) per non esaurire la RAM.
- `prelogin` restituisce un salt finto ma stabile (HMAC con una chiave del server) per i nomi inesistenti, e il login usa un hash fittizio per uguagliare i tempi: non si scoprono gli utenti esistenti.
- Il primo admin si crea **solo dalla rete locale**: le richieste che portano l'intestazione di Cloudflare ricevono 403 finché `allow_remote_setup` è `false`. La creazione è transazionale (un solo admin possibile).
- I temi sono dati non fidati: il server valida colori, nomi file, font e **contrasto WCAG** (≥ 4,5:1 per i testi); il client applica solo valori colore esadecimali e nomi font con caratteri sicuri.

### Cosa resta sul dispositivo

Per la consultazione offline il browser conserva in `localStorage` l'ultima risposta del server (profilo, gruppi con i nomi dei membri, eventi pubblici **in chiaro**, eventi privati **cifrati**, Inbox) e, in IndexedDB, le note (quelle della classe in chiaro, le personali **cifrate**) con gli allegati già visti o appena aggiunti (quelli delle note personali **cifrati**), più in `localStorage` la bozza non ancora inviata di una nota della classe, e il necessario per sbloccare senza rete (salt, parametri Argon2id e DEK **cifrata**). Chi ha in mano il dispositivo sbloccato, con l'accesso ancora attivo, **legge anche gli eventi privati**: la protezione è il blocco schermo del dispositivo. La chiave salvata si può usare ma non esportare dall'app (chi copia l'intero profilo del browser può comunque usarla). Tutto viene cancellato con «Esci» o quando la sessione scade; in quest'ultimo caso restano, cifrate, solo le note personali non ancora arrivate al server, che partono al nuovo accesso (con «Esci» si perdono anche quelle).

### Limiti dichiarati (leggere prima di fidarsi)

1. **Cloudflare vede i dati pubblici.** Il tunnel termina il TLS da loro: eventi pubblici, nomi utente e metadati passano in chiaro per Cloudflare. Vedrebbe anche `auth_key` in transito (non la password). Gli eventi privati sono cifrati prima di partire.
2. **Un operatore malevolo del server può comunque rubare la password**, servendo al browser un JavaScript modificato. La cifratura end-to-end protegge da database, disco e backup letti da altri e da un amministratore *curioso ma onesto*; non da chi controlla attivamente il codice servito. Il requisito «invisibile anche all'admin» è soddisfatto in questo senso, non in senso assoluto.
3. **La chiave di SQLCipher sta in `/data/secrets/db.key`**, accanto al database, e i backup di Umbrel includono la cartella dati. SQLCipher quindi protegge da una copia del solo file `.db` o da un disco estratto da un sistema che non conserva anche i segreti; non è una protezione contro chi legge l'intera cartella. Per questo i contenuti sensibili sono comunque cifrati dal client.
4. **I promemoria hanno un `fire_at` in chiaro** (il server deve sapere quando mandare la notifica): rivela *quando*, non *cosa*. Per un evento privato la notifica dice solo che c'è un impegno in arrivo.
5. **L'IP del client viene da `cf-connecting-ip`.** Se il server è raggiungibile anche dalla LAN senza tunnel, chi si collega direttamente può falsificarlo e aggirare solo il *proprio* limite per IP; il limite per nome utente resta.
6. **La difesa DDoS vera è Cloudflare.** Il server aggiunge solo limiti locali e load shedding.
7. **Chi perde password e chiave di recupero perde i dati privati**, anche passando dal codice dell'admin. Se è l'unico admin a perderle entrambe, non c'è modo di rientrare con quell'account. Creare una chiave di recupero nuova rende inutile la vecchia sul server, ma non nei backup fatti prima.
8. L'admin gestisce solo l'impianto: non fa parte di alcun gruppo, non riceve eventi né notifiche e non può scriverne. Chi in classe fa anche l'admin usa due account.

## 4. Dati

Schema in `server/migrations/` (`001_init.sql`, `002_calendario.sql`; applicate all'avvio, idempotenti). Materie ed etichette di partenza sono righe del database, modificabili.

| Tabella | Contenuto |
|---|---|
| `users` | nome utente normalizzato, ruolo (`admin`, `rappresentante`, `nerd`, `alunno`), hash di `auth_key`, `kdf_salt`, `wrapped_key`, `recovery_wrapped_key`, `profile_blob` cifrato |
| `sessions` | SHA-256 del token, scadenza |
| `groups`, `group_members` | classi e gruppi; `parent_id` lega un gruppo a una classe (solo i suoi membri vi entrano) |
| `tags`, `labels` | materie con colore esadecimale; tipi testuali (interrogazione, ed. Civica, verifica, verifica di recupero, corso scolastico/extrascolastico, rientro, stage FSL, vacanze, altro), con sotto-tipo opzionale; `days_off` segna quelli che occupano giorni interi senza verifiche |
| `events` | pubblici: campi in chiaro; privati: **solo** `payload` cifrato. Un `CHECK` del database impone la separazione. Creatore/modificatore e timestamp registrati dal server, `rev` per la concorrenza, cancellazione logica |
| `reminders` | promemoria opzionali per evento |
| `class_notes`, `note_folders` | note della classe in markdown, in chiaro: versione pubblicata, modifica in attesa (`draft`) con stato e commento, `rev`; cartelle annidate (fino a 5 livelli) dentro le materie |
| `personal_notes` | note personali: per ognuna un solo `payload` cifrato dal dispositivo, la `rev` e gli identificativi degli allegati che usa |
| `files` | allegati delle note: chi li ha caricati, gruppo (nessuno se personali), dimensione e chiave del file; nomi e tipi stanno solo nel testo della nota |
| `event_notes` | note, cartelle o cartelle di materia collegate a un evento, anche in attesa di approvazione |
| `proposals` | modifiche dei «Nerd» in attesa di approvazione (`create`/`update`/`delete`, stato) |
| `inbox` | notifiche per utente: aggiunto, modificato, eliminato, proposta, decisione |
| `changes` | registro ordinato (`seq`) per la sincronizzazione |
| `push_subscriptions`, `push_prefs` | iscrizioni Web Push (legate alla sessione) e cosa vuole ricevere ognuno |
| `invites` | codici invito per gruppo (7 giorni, revocabili, uno attivo per gruppo) |
| `event_history` | cronologia degli eventi pubblici: chi ha cambiato cosa e chi ha approvato |
| `settings`, `plugin_state`, `audit_log`, `backups` | impostazioni di istanza, plugin attivi (per istanza o per utente), registro di audit, elenco dei backup |

## 5. Sincronizzazione e offline

**Oggi**
- Il client rilegge profilo, dati di contorno, eventi e Inbox all'avvio, dopo ogni scrittura, quando torna visibile o online e ogni 60 secondi.
- Ogni evento ha `rev`: la scrittura la dichiara e, se il server ne ha una più recente, risponde 409 invece di sovrascrivere. Vale anche per le proposte: una proposta superata si può solo rifiutare.
- Offline si **consulta** (copia sul dispositivo, §3); le scritture sono disattivate. Vale come offline anche un server che non risponde: errore di rete, lettura oltre 10 secondi, errori del proxy o del tunnel (502, 504, 520–530) e risposte che non sono di TaskHit. In quel caso l'app ricontrolla ogni 15 secondi.
- **Aggiornamenti**: il service worker nuovo si attiva subito; l'app lo cerca all'apertura, al ritorno in primo piano e ogni 15 minuti (`web/src/lib/aggiornamento.ts`) e si ricarica quando non fa perdere nulla (le schermate delicate hanno `data-non-ricaricare`). `web/public/sw-aggiorna.js` ricarica le versioni fino alla 0.12.0, che non lo sanno fare. `sw.js` è servito con `no-store`.

**Da fare**: lettura incrementale `GET /api/sync?since=<seq>` sul registro `changes` (già compilato dal server), canale SSE, coda delle modifiche offline.

## Note

- Il testo è **markdown** compatibile con Obsidian. L'editor (ProseMirror) lo mostra già formattato; gli evidenziatori di altri colori si salvano come `<mark class="verde">`, il testo colorato come `<span class="rosso">`. Il file scaricato trasforma ogni evidenziazione in `==testo==` e il testo colorato in testo normale. Come Obsidian si leggono e si scrivono anche tabelle, cose da fare (`- [ ]`), riquadri (`> [!tipo] Titolo`), `<u>`, `<sup>`, `<sub>`. Nessun altro HTML viene interpretato.
- **Editor**: i comandi stanno in `web/src/lib/note/comandi.ts`, separati dallo schermo. «/» su una riga vuota apre il menu dei blocchi. Sui dispositivi a tocco la barra è appoggiata al bordo di ciò che si vede (`visualViewport`), quindi sopra la tastiera, con un pulsante per chiuderla; sugli schermi larghi accanto alla nota restano cartelle e note (`EsploraNote.svelte`).
- **Della classe**: stanno nei gruppi stabili (non nei gruppi di lavoro), in chiaro sul server, ordinate per materia e cartelle. Rappresentanti e nerd del gruppo pubblicano subito; le note degli altri aspettano la loro approvazione, con possibile richiesta di modifiche. Mentre una modifica aspetta, la classe continua a leggere la versione di prima. Offline si leggono soltanto.
- **Personali**: cifrate con la DEK (dato aggiuntivo `note:<id>`), con materia e cartella dentro il blob. Si leggono e si scrivono anche offline: il dispositivo le tiene in IndexedDB e le manda quando può. Se la stessa nota è cambiata su due dispositivi, la versione del server resta e l'altra diventa una copia: non si perde testo.
- Le richieste di approvazione arrivano nell'Inbox di chi approva; pubblicazioni, modifiche ed eliminazioni a tutto il gruppo; richieste di modifiche e decisioni all'autore.
- **Allegati**: nel testo sono `![nome](allegato:<id>)`. Il file sta in `/data/allegati/<id>`, cifrato con una chiave sua (AES-256-GCM) tenuta nel database; quelli delle note personali arrivano già cifrati dal dispositivo. L'identificativo lo sceglie il dispositivo, così un invio ripetuto non raddoppia. Lo scarica chi lo ha caricato o chi può leggere una nota dello stesso gruppo che lo usa. Il server lo consegna sempre come file generico da scaricare; il tipo lo decide l'app dall'estensione, e SVG e HTML non vengono mai mostrati. Le foto JPEG oltre 1 MB sono ridotte a 2200 px. Un allegato che nessuna nota usa si elimina dopo 7 giorni. «Scarica .zip» dà il markdown con la cartella `allegati/`.
- **Collegamento agli eventi**: a un evento pubblico si collegano note, cartelle o cartelle di materia dello stesso ambito. Rappresentanti e nerd del gruppo dell'evento lo fanno da sé; gli altri lo chiedono, e la richiesta arriva nell'Inbox di chi decide.
- Limiti: 60.000 caratteri per nota, 1.000 note della classe per autore (30 in attesa), 2.000 note personali, 300 cartelle per gruppo; allegati fino a 25 MB l'uno, 500 MB a persona, 5 GB in tutto, 300 invii all'ora.
- Non ci sono ancora: disegni e diagrammi, pagine a quadretti o righe, condivisione tra singole persone.

## Notifiche push

- **Web Push** senza servizi propri di terzi: il server cifra ogni messaggio per il dispositivo (RFC 8291, verificato sull'esempio della RFC) e si firma con una chiave VAPID generata al primo uso e tenuta nel database, quindi nei backup. Google, Apple o Mozilla consegnano senza leggere; sanno però quando e a quale dispositivo.
- Il server chiama **solo** i servizi di notifica dei browser (elenco in `server/src/push.rs`): l'indirizzo lo manda il client e non deve poter puntare altrove. Serve che il server esca su Internet.
- Le novità partono dall'Inbox (ogni 10 secondi), non per chi le ha scritte; quelle già lette non partono. «Non disturbare» (22–07, fuso dell'istanza) le trattiene fino al mattino; più di tre insieme diventano un riepilogo.
- Annunci: li pubblica un rappresentante in un suo gruppo stabile (non nei gruppi di lavoro), al massimo 20 all'ora, e sono in chiaro sul server. Quelli **importanti** partono anche con «Non disturbare», anche se la persona ha spento gli annunci, e non finiscono nei riepiloghi; una menzione arriva anche con gli annunci spenti. Le menzioni sono salvate come identificativi: seguono i cambi di nome e l'eliminazione dell'account.
- Promemoria: «la sera prima» alle 19, gli altri all'ora dell'evento ma tra le 7 e le 21. Quelli pubblici li calcola il server (se l'evento riguarda una persona, avvisano solo lei); quelli privati il dispositivo, che manda solo gli orari.
- L'iscrizione cade con la sessione (uscita, cambio password, sospensione, scadenza dopo 30 giorni); al nuovo accesso l'app la rifà da sola.

## Dispositivi e impostazioni

- Un dispositivo è una sessione. Il modello lo dichiara l'app stessa ed è solo un'etichetta: Apple non dice quale iPhone o Mac sia, Chrome su Android di solito sì.
- Disconnettere un dispositivo richiede la password e vale dalla sua richiesta successiva; la copia consultabile offline resta lì finché non si ricollega.
- Tema, modalità e lingua stanno nell'account: vince la scelta fatta per ultima su un dispositivo e arrivata al server. Il permesso delle notifiche resta di ogni dispositivo.

## API

| Percorso | Contenuto |
|---|---|
| `GET /api/events`, `POST /api/events`, `PUT /api/events/{id}`, `POST …/delete`, `GET …/history` | eventi; per un nerd le scritture pubbliche diventano proposte |
| `GET /api/proposals`, `POST …/{id}/decide` | approvazioni |
| `GET /api/notes`, `POST /api/notes`, `PUT /api/notes/{id}`, `POST …/review`, `…/delete`, `POST /api/note-folders`, `PUT …/{id}`, `POST …/delete`, `POST /api/inbox/notes/{id}/read` | note della classe e cartelle |
| `GET /api/personal-notes`, `PUT …/{id}`, `POST …/delete` | note personali (blob cifrati) |
| `PUT /api/files/{id}`, `GET …` | allegati delle note |
| `POST /api/note-links`, `POST …/{id}/decide`, `…/delete` | appunti collegati agli eventi |
| `GET /api/inbox`, `POST /api/inbox/read` | notifiche e annunci |
| `POST /api/announcements`, `POST …/{id}/delete` | annunci (rappresentanti) |
| `GET /api/push`, `PUT …/subscription`, `POST …/subscription/delete`, `PUT …/prefs`, `POST …/test`, `PUT /api/events/{id}/reminders` | notifiche push e promemoria degli eventi privati |
| `POST /api/me/keys`, `/api/me/password`, `/api/me/recovery`, `/api/auth/recover/start`, `/api/auth/recover`, `/api/auth/reset`, `/api/users/{id}/reset-code` | cambio e recupero della password |
| `GET /api/meta`, `POST /api/tags`, `POST /api/labels` (`PATCH`/`DELETE …/{id}`), `PUT /api/settings`, `PUT /api/plugins/{id}` | materie, etichette, gruppi, impostazioni |
| `GET /api/users`, `PATCH …/{id}`, `POST …/accept`, `…/reject`, `POST /api/groups` | persone (admin); richieste e gruppi anche ai rappresentanti, per la propria classe (`PUT /api/groups/{id}/members`, `PATCH`/`DELETE /api/groups/{id}`, `GET …/{id}/impact`) |
| `POST /api/work-groups`, `PUT …/{id}`, `POST …/extend`, `…/close`, `…/delete` | gruppi di lavoro (rappresentanti e capogruppo) |
| `GET /api/moderation`, `POST /api/users/{id}/sanction`, `PUT /api/me/photo`, `POST …/delete`, `GET /api/users/{id}/photo` | moderazione e foto profilo |
| `GET /api/invites`, `POST /api/invites`, `POST …/revoke`, `POST /api/join` | inviti; chi si iscrive resta in attesa dell'admin |
| `GET /api/backups`, `POST /api/backups`, `PUT …/settings`, `GET …/{nome}`, `POST …/{nome}/delete`, `…/restore`, `POST …/upload`, `POST /api/setup/restore` | backup e ripristino (admin; l'ultimo solo su un'installazione vuota) |
| `GET /api/me`, `PATCH /api/me`, `PUT /api/me/settings`, `GET /api/admin/status` | profilo, impostazioni che seguono la persona e stato del server |
| `GET /api/me/sessions`, `POST …/revoke`, `PUT /api/me/device` | dispositivi collegati; per disconnetterne serve la password |

## Backup

- Un backup è un `.tar` con `manifest.json`, copia coerente del database (`VACUUM INTO`, cifrata se si usa SQLCipher), `db.key` e temi. L'elenco è il contenuto della cartella, non la tabella `backups` (non usata).
- **Allegati una volta sola**: non stanno dentro ogni archivio ma in `backups/allegati/<id>-<impronta della chiave>`, come collegamento al file dell'app (copia se il disco non lo permette), quindi finché il file esiste anche nell'app non occupano altro spazio. Il manifesto li elenca (`format` 2; senza allegati resta 1). Un file resta finché almeno un backup conservato lo richiama; se un manifesto non si legge non si toglie nulla.
- **Scaricamento**: «Completo» è un unico `.tar` con gli allegati dentro, composto mentre parte, e basta a se stesso; «Solo dati» è l'archivio com'è sul disco. Un archivio completo ricaricato viene di nuovo separato.
- Pianificazione (giorni, ora nel fuso dell'istanza, quanti conservarne) nelle `settings`; il server controlla ogni minuto e recupera l'ultimo orario saltato. L'eliminazione dei vecchi avviene solo quando ne nasce uno nuovo.
- Nella cartella per la seconda copia gli allegati finiscono, una volta sola, nella sottocartella `allegati/`.
- Ripristino: gli allegati elencati si cercano nell'archivio, poi nella cartella comune, poi in quella delle copie; quelli che non si trovano vengono contati e detti a chi ripristina. L'archivio è controllato in una cartella di lavoro privata (si leggono solo le voci previste, `integrity_check`, schema non più recente, almeno un admin, migrazioni), poi il contenuto sostituisce il database attivo in un'unica transazione (API di backup di SQLite). La chiave dell'installazione resta la sua, le sessioni vengono chiuse. Dall'admin richiede la password e salva prima una copia di sicurezza.
- Limiti: un backup «solo dati» da solo non porta gli allegati (su un'installazione nuova serve la cartella delle copie); il file caricato non può superare 6 GB (il database dentro, 256 MB); attraverso il tunnel di Cloudflare i file grandi possono essere rifiutati, e allora conviene caricarli dalla rete locale; la copia esterna non è verificata né sfoltita; il contenuto dell'archivio non è protetto da una password propria.

## 6. Ruoli

| | Admin | Rappresentanti | Nerd | Alunni |
|---|---|---|---|---|
| Persone, ruoli, classi, backup | ✓ | — | — | — |
| Inviti e richieste di iscrizione | ✓ | solo la propria classe | — | — |
| Creare gruppi e sceglierne i membri | ✓ | dentro la propria classe | — | — |
| Rinominare ed eliminare classi e gruppi | ✓ | solo i gruppi dentro la propria classe | — | — |
| Plugin per tutti | ✓ | ✓ | — | — |
| Fare parte della classe e vedere il calendario | — | ✓ | ✓ | ✓ |
| Materie e tipi di evento | — | ✓ | — | — |
| Approvare/rifiutare proposte | — | ✓ | — | — |
| Note della classe: pubblicare, approvare, gestire le cartelle | — | ✓ | ✓ | — |
| Note della classe da far approvare, note personali | — | ✓ | ✓ | ✓ |
| Modificare eventi pubblici direttamente | — | ✓ | proposta da approvare | — |
| Interrogazioni ed eventi personali | — | ✓ | ✓ | ✓ |
| Proporre modifiche agli eventi pubblici | — | — | ✓ | non può |

**Gruppi di lavoro** (`server/src/work.rs`): sono gruppi con `expires_at`, interni a una classe. Li creano i rappresentanti, durano al massimo 90 giorni in tutto e al loro interno conta il capogruppo (`leader_id`), non il ruolo: pubblica e approva; gli altri membri propongono. Li gestiscono rappresentanti della classe e capogruppo; eliminarli subito spetta ai rappresentanti. Gli eventi li ricevono solo i membri e non si spostano da o verso un altro gruppo. Alla scadenza: sola lettura; dopo 30 giorni il server li elimina con eventi e proposte. L'admin non li vede nell'interfaccia né li modifica (resta chi controlla il server: vale la nota sulla fiducia).

**Nomi, foto, moderazione.** La chiave d'accesso è «nome cognome» normalizzato (minuscole, senza accenti, apostrofi e trattini): è unica. Gli account precedenti entrano col vecchio nome utente e completano il nome. Le foto (JPEG/PNG/WebP fino a 150 kB, ridotte dal client) stanno nel database, **non** sono cifrate end-to-end, e le scarica solo chi condivide un gruppo o gestisce la persona. La moderazione (`server/src/moderation.rs`): l'admin agisce su chiunque tranne se stesso, il rappresentante su alunni e nerd della propria classe e non sui blocchi decisi dall'admin; il motivo del blocco si comunica solo a chi presenta la password giusta; chi deve cambiare nome può soltanto leggere.

I permessi si applicano **sul server** (mai solo nell'interfaccia). Rappresentanti e nerd agiscono solo sui gruppi di cui fanno parte. La visibilità di un evento non si cambia dopo la creazione. Accessi, ruoli, gruppi, inviti e decisioni sulle proposte vanno nell'`audit_log`.

## 7. Temi

Un tema è **un solo file JSON** in `/data/themes/`. Il server ne carica l'elenco a ogni richiesta, quindi aggiungerne uno non richiede riavvii.

```json
{
  "nome": "Carta",
  "chiaro": { "sfondo": "#F1F0EB", "superficie": "#FAFAF7", "inchiostro": "#17171B", "inchiostro2": "#4F4F58",
              "attenuato": "#6B6B73", "filetto": "#D8D7D0", "accento": "#2C3FD1", "suAccento": "#FFFFFF" },
  "scuro":  { "sfondo": "#131316", "superficie": "#1C1C21", "inchiostro": "#ECEBE6", "inchiostro2": "#B4B3BA",
              "attenuato": "#8F8E97", "filetto": "#2F2F36", "accento": "#8F9BFF", "suAccento": "#131316" },
  "font": { "titoli": "Instrument Serif", "testo": "Geist", "dati": "Geist Mono" }
}
```

Ogni tema ha **sempre entrambe le versioni**: un file senza `chiaro` o senza `scuro` non è valido, e ciascuna versione deve superare i controlli di contrasto. Inclusi: Carta, Quaderno, Lavagna. In «Aspetto» si scelgono, separatamente, il tema e la modalità (chiaro, scuro, sistema). I file non validi non fanno fallire l'app: compaiono in `invalid` con il motivo. All'avvio i predefiniti rimasti nel formato precedente vengono sostituiti (se modificati a mano, restano come `.json.vecchio`).

## Lingue

L'italiano è la lingua di partenza ed è scritto nel codice: ogni testo passa da `t('…')` (`web/src/lib/i18n.ts`) e la frase italiana è la chiave. Un file di lingua è `{ "nome": …, "testi": { "italiano": "traduzione" } }`; i segnaposto `{nome}` si conservano. L'inglese è incluso nel server (`server/languages-default/`), così si aggiorna con l'app; i file in `/data/languages/` aggiungono lingue o ritoccano quelle incluse. L'interfaccia scarica la lingua prima di caricarsi e ne tiene una copia per l'offline; cambiarla ricarica l'app. Si traducono anche i messaggi d'errore del server e i tipi di evento predefiniti, non ciò che scrivono le persone. Un test (`i18n.test.ts`) fallisce se un testo non ha la traduzione inglese.

## 8. Plugin

Oggi c'è un solo plugin interno, il **grafico del carico**, attivabile per l'istanza (admin e rappresentanti) o per utente. Il sistema qui sotto è **da implementare**.

Manifest JSON con id, nome, permessi richiesti e punti di aggancio (vista, widget, impostazioni). I plugin di prima parte sono compilati nell'app; quelli di terzi girerebbero in un `iframe` con `sandbox` e comunicazione via `postMessage`, senza accesso alla DEK. Stato (`plugin_state`): attivo per istanza (decidono admin e rappresentanti) o per utente.

## 9. Distribuzione: Docker, Umbrel, Cloudflare

- **Immagine** (`Dockerfile`): 3 fasi (web → server con `--features sqlcipher` → `distroless/cc` non root). Nessuna shell nell'immagine; `HEALTHCHECK` con `taskhit-server healthcheck`. Si costruisce per `linux/amd64` e `linux/arm64` con `docker buildx` (workflow GitHub `.github/workflows/docker.yml`, parte sui tag `v*`).
- **Store Umbrel** (`umbrel-store/`): `umbrel-app-store.yml` + `tombino104-taskhit/` (manifest e compose). Il compose usa `user: "1000:1000"`, `read_only`, `cap_drop: ALL`, `no-new-privileges`, dati in `${APP_DATA_DIR}/data/app` e `PROXY_AUTH_ADD: "false"`, perché i compagni accedono dal tunnel con le credenziali di TaskHit e non con quelle di Umbrel.
- **Tunnel**: punta il tunnel Cloudflare all'indirizzo dell'app su Umbrel. Imposta `TASKHIT_PUBLIC_URL` con l'indirizzo pubblico. Crea l'admin **prima** di pubblicare il tunnel (o abilita `allow_remote_setup` per il solo primo avvio).
- Tutta la configurazione è in `config.toml` o in variabili `TASKHIT_*` (vedi `config.example.toml`): nulla è scritto nel codice.

## 10. Stato dell'implementazione

**Fatto e verificato** (novembre 2026, su macOS arm64)
- Server: tutto ciò che c'era più eventi, proposte, Inbox, persone, gruppi, inviti, impostazioni. più backup e ripristino. 24 test di integrazione e 4 unitari passati, anche con `--features sqlcipher`.
- Client: tutte le schermate del design (Oggi, Calendario giorno/settimana/mese, vista larga con barra laterale, Filtri, Evento, Nuovo evento, Inbox, Approvazioni, Profilo, Aspetto, Plugin, Persone, Backup, Setup guidato) più accesso, iscrizione e ricerca. 22 test, controllo dei tipi senza errori, build PWA.
- Test end-to-end del client contro il server: passato.
- Nel browser, contro un server locale con dati di prova: setup in cinque passi, accesso, creazione di un evento privato, blocco e sblocco (anche a server spento), approvazione con «Annulla», accettazione di un iscritto, temi chiaro e scuro, 390 px e 1440 px.
- Backup: creazione, scaricamento, password errata e ripristino nel browser; ripristino su un server locale vuoto.
- Corretti due difetti che nel browser impedivano l'uso: la CSP bloccava WebAssembly (quindi setup e accesso) e i font incorporati come `data:`.

**Presente nell'interfaccia ma non funzionante** (comandi disattivati e indicati «in arrivo»): caricamento di un tema, installazione di plugin.

**Non ancora implementato**: sincronizzazione incrementale e coda offline, sistema dei plugin.

**Non verificato**
- Notifiche: provate con Chrome su macOS attraverso il servizio di Google; non ancora su iPhone, Android o Firefox veri.
- Su un Umbrel vero la 0.1.2 è installata e raggiungibile dal tunnel. Restano da provare lì i backup e la cartella per la seconda copia.
- `requiresHttps: true` con `manifestVersion: 2.0` presume UmbrelOS 2.x; il cookie `__Host-` richiede HTTPS. Se la tua versione è precedente, va riverificato.
- Prove su telefoni veri (Safari/iOS compreso), tempo di Argon2id su dispositivi lenti, installazione come PWA, comportamento di `Origin`/`Host` dietro il proxy di Umbrel.
- Uso con molti utenti contemporanei.

## 11. Licenza

PolyForm Noncommercial 1.0.0: consente uso, modifica e distribuzione per scopi non commerciali (personale, scolastico, di ricerca); vieta l'uso commerciale e la rivendita, comprese le versioni modificate. È una licenza *source-available*, **non** open source secondo l'OSI: su GitHub il repository è pubblico, ma non si può chiamare «open source». Le dipendenze mantengono le proprie licenze. Il file `LICENSE` riporta come titolare «Lorenzo»: sostituisci con nome o handle corretto. Se serve certezza legale, fatti consigliare da un professionista.

## 12. Roadmap

1. **Sync** incrementale e live (SSE), coda offline, risoluzione dei conflitti.
2. Caricamento dei temi.
3. Sistema dei **plugin**.
4. Idee future: widget desktop, consigliere «giorno troppo carico», sincronizzazione con calendari nativi.

## 13. Rischi aperti

- Dipendenze molto recenti (Axum 0.8, Argon2 0.6, rusqlite 0.43, TypeScript 7, Vite 8): vanno aggiornate con regolarità e tenute con `Cargo.lock` / `package-lock.json`.
- Un `Mutex<Connection>` basta oggi; se le scritture crescono, valutare un pool di sola lettura.
- `npm audit` segnala 4 avvisi di gravità media in dipendenze di strumenti di build (`workbox-build` → `glob`/`minimatch`); non finiscono nell'app distribuita, ma vanno ricontrollati.
