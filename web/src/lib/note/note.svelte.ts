// Le note sullo schermo: quelle della classe (copia di sola lettura quando manca il server) e quelle
// personali, che si scrivono sempre e partono appena il server risponde.
import { api, type CartellaNote, type Collegamento, type NotaClasse, type NoteClasse } from '../api';
import { t } from '../i18n';
import { app, apriNota, cifraNota, messaggio, quandoSiDimentica, quandoSincronizzato } from '../store.svelte';
import { bozza } from './bozza';
import { magazzino, metti, prendi, spedisci, togli, unisci, type Canale, type Personale } from './archivio';
import { riferimenti } from './allegati';
import { dimentica, mandaPrivati } from './file';
import { nuovoId } from './id';
import type { NotaPersonale } from './cartelle';

export type PersonaleAperta = NotaPersonale & { attesa: boolean; errore?: string };

export const note = $state({
  classe: [] as NotaClasse[],
  cartelle: [] as CartellaNote[],
  collegamenti: [] as Collegamento[],
  personali: [] as PersonaleAperta[],
  /** Note personali presenti ma non leggibili finché non si sblocca. */
  bloccate: 0,
  /** Si è almeno letta la copia sul dispositivo. */
  pronte: false,
});

/** Di chi sono le note sullo schermo. */
let di = '';

const utente = (): string => (app.utente && app.utente.role !== 'admin' ? app.utente.id : '');

function svuota(): void {
  note.classe = []; note.cartelle = []; note.collegamenti = []; note.personali = []; note.bloccate = 0; note.pronte = false; di = '';
}

async function componi(chi: string): Promise<void> {
  const voci = await magazzino(chi).leggi().catch(() => [] as Personale[]);
  const aperte: PersonaleAperta[] = [];
  let bloccate = 0;
  for (const v of voci) {
    if (v.eliminata) continue;
    const campi = await apriNota<Omit<NotaPersonale, 'id'>>(v.id, v.payload);
    if (campi) aperte.push({ ...campi, id: v.id, attesa: v.sporca, errore: v.errore });
    else bloccate++;
  }
  if (chi !== utente()) return;
  note.personali = aperte;
  note.bloccate = bloccate;
}

/** Mostra quello che c'è sul dispositivo. */
export async function carica(): Promise<void> {
  const chi = utente();
  if (!chi) return;
  if (di !== chi) { svuota(); di = chi; }
  if (!note.pronte) {
    const copia = await prendi<NoteClasse>(`classe:${chi}`);
    if (chi !== utente()) return;
    if (copia && !note.classe.length) { note.classe = copia.notes; note.cartelle = copia.folders; note.collegamenti = copia.links ?? []; }
  }
  await componi(chi);
  note.pronte = true;
}

const canale: Canale = {
  async salva(id, payload, rev, allegati) {
    await mandaPrivati(utente(), allegati);
    return api.salvaNotaPersonale(id, payload, rev, allegati);
  },
  elimina: (id, rev) => api.eliminaNotaPersonale(id, rev),
  elenco: async () => (await api.notePersonali()).notes,
  async copia(n) {
    const campi = await apriNota<Omit<NotaPersonale, 'id'>>(n.id, n.payload);
    if (!campi) return null;
    const id = nuovoId();
    return { id, payload: await cifraNota(id, { ...campi, title: t('{titolo} (copia)', { titolo: campi.title }) }), allegati: n.allegati, rev: 0, sporca: true, eliminata: false };
  },
};

async function giro(): Promise<void> {
  const chi = utente();
  if (!chi) return;
  await carica();
  if (!app.online) return;
  const classe = await api.note();
  if (chi !== utente()) return;
  note.classe = classe.notes;
  note.cartelle = classe.folders;
  note.collegamenti = classe.links;
  await metti(`classe:${chi}`, classe).catch(() => { /* senza spazio resta solo in memoria */ });
  const m = magazzino(chi);
  const server = await api.notePersonali();
  if (chi !== utente()) return;
  await m.cambia((qui) => unisci(qui, server.notes));
  await spedisci(m, canale, messaggio);
  await componi(chi);
}

let inCorso: Promise<void> | null = null;
let ancora = false;
/** Rimette in pari con il server. Una richiesta arrivata a giro iniziato ne fa partire un altro. */
export function aggiorna(): Promise<void> {
  if (inCorso) { ancora = true; return inCorso; }
  inCorso = (async () => {
    try { do { ancora = false; await giro(); } while (ancora); }
    catch { /* si riprova alla prossima sincronizzazione */ }
    finally { inCorso = null; }
  })();
  return inCorso;
}

export { nuovoId };

/** Salva sul dispositivo; l'invio parte da solo. */
export async function salvaPersonale(nota: NotaPersonale): Promise<void> {
  const chi = utente();
  const { id, title, body, tag_id, folder, created_at, updated_at } = nota;
  const payload = await cifraNota(id, { title, body, tag_id, folder, created_at, updated_at });
  await magazzino(chi).cambia((voci) => {
    const prima = voci.find((v) => v.id === id);
    const nuova: Personale = { id, payload, allegati: riferimenti(body), rev: prima?.rev ?? 0, sporca: true, eliminata: false };
    return prima ? voci.map((v) => (v.id === id ? nuova : v)) : [nuova, ...voci];
  });
  await componi(chi);
  void aggiorna();
}

export async function eliminaPersonale(id: string): Promise<void> {
  const chi = utente();
  await magazzino(chi).cambia((voci) => voci.map((v) => (v.id === id ? { ...v, eliminata: true, errore: undefined } : v)));
  await componi(chi);
  void aggiorna();
}

quandoSincronizzato(() => void aggiorna());
quandoSiDimentica(async (chi, uscita) => {
  svuota();
  if (!chi) return;
  await togli(`classe:${chi}`);
  await dimentica(chi, uscita);
  // A sessione scaduta ciò che non è ancora partito resta, cifrato; uscendo apposta si cancella tutto.
  if (uscita) { bozza.scorda(chi); await togli(`personali:${chi}`); }
  else await magazzino(chi).cambia((v) => v.filter((x) => x.sporca || x.eliminata)).catch(() => {});
});
