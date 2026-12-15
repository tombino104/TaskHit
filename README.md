<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/logo-scuro.svg">
    <img src="docs/brand/logo-chiaro.svg" alt="TaskHit" width="360">
  </picture>
</p>


<p align="center">
  <strong>Il calendario condiviso della classe, privato e Open Source.</strong><br>
  Verifiche e interrogazioni visibili a tutti, mentre gli impegni privati sono cifrati sul dispositivo.
</p>

<p align="center">
  <a href="https://github.com/tombino104/TaskHit/actions/workflows/docker.yml"><img alt="Build dell'immagine" src="https://github.com/tombino104/TaskHit/actions/workflows/docker.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="Licenza PolyForm Noncommercial 1.0.0" src="https://img.shields.io/badge/licenza-PolyForm%20NC%201.0.0-17171B"></a>
</p>

https://github.com/user-attachments/assets/f56bc1ae-287c-4009-bc79-a8b017b97828

![Quattro schermate sul telefono: Oggi, Calendario, Evento e Approvazioni](docs/img/telefono.png)

*Le schermate usano dati demo.*

## Cosa fa

- **Calendario** per giorno, settimana e mese, con materie di vari colori, tipi di evento, filtri e ricerca. Si scorre con le frecce, con il dito o con il trackpad; «Oggi» riporta alla data di oggi.
- **Interrogazioni a turno**: il rappresentante apre le date con i posti, la classe si prenota (vale chi arriva prima) e i nomi si vedono dentro l'evento; chi non sceglie si può estrarre a sorte.
- **Plugin a livelli**: l'admin li mette a disposizione, i rappresentanti li accendono in classe, ognuno nasconde per sé solo quelli personali.
- **Crea dal «+»**: i rappresentanti scelgono tra evento, interrogazione a turno e annuncio. La scheda dell'evento tiene aperti titolo, tipo e materia; il resto si apre al tocco.
- **Vacanze e stage** su più giorni, disegnati sul calendario come una linea continua: creando una verifica si vede se il giorno è libero.
- **Notifiche push** per novità, richieste da approvare e promemoria; il testo è cifrato per il singolo dispositivo.
- **Eventi privati** cifrati sul dispositivo: nemmeno l'amministratore del server li riceve in chiaro.
- **Oggi** con la prossima verifica; su computer a due colonne, con orario, grafico e materie di domani.
- **Home sul computer**: gli eventi stanno di lato, in un riquadro che scorre, oppure sotto la giornata; i giorni dopo oggi si possono nascondere. Le scelte restano nell'account.
- **Orario** della classe: un pallino acceso segna le ore con una verifica o un'interrogazione nella settimana, con l'elenco sotto.
- **Indietro scorrendo**: nelle pagine con «Indietro» basta scorrere di lato con il dito o con due dita sul trackpad; nell'app installata anche dal bordo dello schermo.
- **Appunti** personali su ogni evento: testo semplice, cifrato, visibile solo a chi lo scrive.
- **Link** a slide, documenti, video e altre pagine dentro ogni evento: sul server resta solo l’indirizzo.
- **Ruoli**: l'admin gestisce solamente la parte tecnica quindi il server (persone, ruoli, classi, backup) e non fa parte della classe; i rappresentanti gestiscono eventi, inviti, gruppi interni alla classe e i plugin della classe; le modifiche dei nerd aspettano la loro approvazione; gli alunni hanno eventi privati.
- **Inbox** con aggiunte, modifiche ed eliminazioni degli eventi pubblici, che si può svuotare; le proposte da approvare sono nella stessa pagina.
- **Chat rappresentanti**: una per classe, solo testo, con le menzioni (`@nome`). La leggono e la scrivono solo i rappresentanti, quando nella classe sono almeno due; i messaggi nuovi arrivano anche come notifica, e si vede quando qualcuno sta scrivendo.
- **Bacheca**: gli annunci dei rappresentanti, con menzioni (`@nome`), sono foglietti appesi in una scheda dell'Inbox, da timbrare con la presa visione; quelli importanti vengono notificati subito.
- Si entra con **nome, cognome e password**; foto profilo visibile ai compagni.
- **Dispositivi collegati**: ognuno vede dove è entrato e con la password disconnette quello che vuole. Tema, modalità, lingua e scelte sulle notifiche lo seguono da un dispositivo all'altro.
- **Nerd scelti in classe**: il rappresentante passa un compagno da alunno a Nerd e viceversa da **La mia classe**.
- **Ricarica**: nell’app installata sul telefono si tira la pagina verso il basso; su computer c’è il pulsante accanto al nome, in alto a sinistra.
- **Menù comprimibile**: su schermo largo il menù a sinistra si può stringere alle sole icone, con il pulsante accanto a quello di ricarica. In cima c’è il logo, in fondo il profilo e in mezzo, centrate, le voci; anche l’elenco delle materie si può chiudere. Le scelte restano su quel dispositivo.
- **Da un evento all’altro**: nella pagina di un evento si passa al precedente o al successivo con il dito o il trackpad; su schermo largo anche con le frecce ai lati o da tastiera.
- **Moderazione**: sospensione (anche a tempo), espulsione o richiesta di cambiare nome, con motivo.
- **Password**: si cambia dal profilo. Chi la dimentica usa la chiave di recupero e tiene tutto; chi ha perso anche quella chiede un codice all'admin, e i suoi dati privati si cancellano.
- **Materie, tipi e gruppi** si rinominano e si eliminano. Togliendo una materia o un tipo gli eventi restano; togliendo una classe o un gruppo si cancellano anche i suoi eventi pubblici, dopo conferma.
- **Eliminazione account**: solo l'admin. Si cancellano i dati personali; gli eventi pubblicati per la classe rimangono.
- **Classi, gruppi e inviti** con conferma dell'amministratore o di un rappresentante.
- **Gruppi di lavoro** temporanei (al massimo 90 giorni), composti dai rappresentanti trascinando i nomi: ognuno ha un capogruppo e i suoi eventi li vedono solo i membri.
- **Temi** in un singolo file JSON, chiari e scuri: quattro già pronti (Carta, Quaderno, Lavagna, Glicine).
- **Consultazione offline** e installazione come app (PWA) su telefono e computer. Anche a server spento si possono creare eventi: partono da soli quando torna (su Android e con Chrome o Edge anche ad app chiusa; su iPhone, Safari e Firefox riaprendo l’app).
- **Pubblicazione programmata**: i rappresentanti preparano un evento della classe e scelgono quando farlo uscire, con i minuti di cinque in cinque.
- **Grafico del carico** della settimana.

**In arrivo:** plugin installabili, caricamento dei temi dall'app.

I limiti di sicurezza e ciò che non è stato verificato sono in [`ARCHITETTURA.md`](ARCHITETTURA.md): leggilo prima di affidare all'app dati veri.

## Sul computer

![Vista della settimana su schermo largo, con barra laterale e grafico del carico](docs/img/computer.png)

## Temi

Ogni tema è un solo file JSON con la versione **chiara** e quella **scura**: si sceglie il tema e, a parte, la modalità.

![La stessa schermata con diversi colori](docs/img/temi.png)

## Lingue

L'app è in **italiano** e in **inglese**; di partenza segue la lingua del dispositivo e si cambia in «Aspetto» (o dalla schermata di accesso). Per aggiungerne una, copia in `/data/languages/` un file con il codice della lingua, per esempio `fr.json`:

```json
{ "nome": "Français", "testi": { "Salva": "Enregistrer", "Annulla": "Annuler" } }
```

Le chiavi sono i testi italiani; quelli mancanti restano in italiano. L'elenco completo è in [server/languages-default/en.json](server/languages-default/en.json). Un file `en.json` nella cartella ritocca solo i testi inglesi che contiene.

## Com'è fatta

Server in **Rust** (Axum, SQLite con SQLCipher) e interfaccia in **Svelte 5** + TypeScript, distribuiti in un'unica immagine Docker.

## Provarlo in locale

```bash
# 1. interfaccia
cd web && npm ci && npm run build && cd ..

# 2. server (senza cifratura del database, solo per prove; cookie non Secure perché http)
cd server
TASKHIT_DATA_DIR=./data TASKHIT_WEB_DIR=../web/dist TASKHIT_BIND=127.0.0.1:8080 TASKHIT_COOKIE_SECURE=false \
  cargo run --release
# apri http://127.0.0.1:8080 e segui la configurazione guidata
```

Sviluppo dell'interfaccia con ricarica a caldo: `cd web && npm run dev` (inoltra `/api` a `127.0.0.1:8080`).

## Test

```bash
cd server && cargo test                 # 39 test di integrazione e 11 unitari
cd web && npm test                      # crittografia, date, eventi, temi, traduzioni
cd web && npx svelte-check --tsgo       # tipi

# end-to-end del client contro un server vuoto in esecuzione
cd web && TASKHIT_E2E_URL=http://127.0.0.1:8080 npx vitest run src/lib/e2e.test.ts
```

## Produzione

- **Immagine**: ogni tag `v*` la costruisce con GitHub Actions per `amd64` e `arm64` (SQLCipher incluso) e la pubblica come `ghcr.io/tombino104/taskhit:<versione>`.
- **Configurazione**: `config.example.toml` o variabili `TASKHIT_*`.
- **HTTPS obbligatorio**: fuori da `localhost`, in HTTP il browser disattiva la crittografia e l'app mostra «Serve HTTPS».
- **Primo avvio**: crea subito l'amministratore. Il setup è bloccato per chi arriva dal tunnel Cloudflare, salvo `TASKHIT_ALLOW_REMOTE_SETUP=true`.

## Installazione su UmbrelOS

> Cosa è stato provato e cosa no è scritto in [`ARCHITETTURA.md`](ARCHITETTURA.md).

1. Serve un [community app store](https://github.com/getumbrel/umbrel-community-app-store): un repository con `umbrel-app-store.yml` nella radice. Se non ne hai uno, parti dal contenuto di `umbrel-store/`.
2. Copia nello store la cartella `umbrel-store/tombino104-taskhit/`. Il nome della cartella e l'`id` dell'app devono iniziare con l'`id` dello store.
3. In UmbrelOS aggiungi lo store e installa TaskHit.
4. Dai all'app un indirizzo HTTPS (per esempio con un tunnel Cloudflare) e imposta `TASKHIT_PUBLIC_URL`.
5. Apri quell'indirizzo e completa la configurazione guidata. Se passi dal tunnel, imposta `TASKHIT_ALLOW_REMOTE_SETUP: "true"` solo il tempo di creare l'amministratore, poi toglilo.

## Backup

Da *Profilo → Backup* l'amministratore sceglie quando farli (di partenza: ogni notte alle 03:00, conservando gli ultimi 14), li scarica e li ripristina.

- **Cosa contengono**: database, la chiave che lo apre, i temi e le lingue aggiunte. Chi ha il file ha i dati pubblici e gli account: conservalo al sicuro. Gli eventi privati restano cifrati.
- **Dove stanno**: in `backups/` dentro la cartella dei dati. Se disinstalli l'app o si guasta il disco spariscono con lei: scaricali ogni tanto, oppure scegli una cartella per la seconda copia (su Umbrel nelle impostazioni dell'app; altrove con `TASKHIT_BACKUP_COPY_DIR`). La seconda copia non viene mai sfoltita.
- **Ripristino**: dall'archivio, con la password; prima viene salvata una copia dello stato attuale e poi tutti accedono di nuovo. Su un'installazione nuova: *Hai un backup? Ripristinalo*, nella prima schermata (dall'indirizzo di casa).

## Licenza

[PolyForm Noncommercial 1.0.0](LICENSE): il codice è visibile (*source-available*), l'uso non commerciale è libero, l'uso commerciale e la rivendita sono vietati. Non è una licenza open source.


## Contributi 
- @tombino104 e @toto-exe e @GoodOlCactus
- Claude
