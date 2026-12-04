// I byte degli allegati. Quelli appena aggiunti stanno sul dispositivo finché non partono; quelli già
// visti restano in copia, così si rivedono senza rete. Nelle note personali sono cifrati, qui e sul server.
import { api } from '../api';
import { t } from '../i18n';
import { app, apriByte, cifraByte } from '../store.svelte';
import { MASSIMO, cambiaRiferimento, nomeAllegato, riferimenti } from './allegati';
import { chiavi, metti, prendi, togli } from './archivio';
import { nuovoId } from './id';

interface Locale {
  dati: ArrayBuffer;
  /** Cifrato con la chiave dei dati: appartiene a una nota personale. */
  cifrato: boolean;
  /** Non è ancora sul server. */
  daMandare: boolean;
  /** Il gruppo per cui è già sul server. */
  gruppo?: string;
}

const chiave = (chi: string, id: string) => `file:${chi}:${id}`;
const locale = (chi: string, id: string) => prendi<Locale>(chiave(chi, id));
const tieni = (chi: string, id: string, v: Locale) => metti(chiave(chi, id), v);
/** Per le copie: se il dispositivo non ha spazio si farà senza. */
const copia = (chi: string, id: string, v: Locale) => tieni(chi, id, v).catch(() => {});

/** Le foto grandi si riducono prima di partire: si leggono uguale e pesano un decimo. */
async function riduci(f: File): Promise<Blob> {
  if (f.type !== 'image/jpeg' || f.size < 1_000_000) return f;
  try {
    const immagine = await createImageBitmap(f, { imageOrientation: 'from-image' });
    const scala = Math.min(1, 2200 / Math.max(immagine.width, immagine.height));
    const tela = Object.assign(document.createElement('canvas'), { width: Math.round(immagine.width * scala), height: Math.round(immagine.height * scala) });
    tela.getContext('2d')!.drawImage(immagine, 0, 0, tela.width, tela.height);
    immagine.close();
    const ridotta = await new Promise<Blob | null>((si) => tela.toBlob(si, 'image/jpeg', 0.85));
    return ridotta && ridotta.size < f.size ? ridotta : f;
  } catch { return f; }
}

/** Mette da parte un file scelto: partirà quando la nota viene salvata. */
export async function aggiungi(chi: string, f: File, privata: boolean): Promise<{ id: string; nome: string }> {
  const nome = nomeAllegato(f.name || 'file');
  const ridotto = await riduci(f);
  if (!ridotto.size) throw new Error(t('{nome}: il file è vuoto.', { nome }));
  if (ridotto.size > MASSIMO) throw new Error(t('{nome}: il file è troppo grande (al massimo 25 MB).', { nome }));
  const id = nuovoId();
  const dati = await ridotto.arrayBuffer();
  await tieni(chi, id, { dati: privata ? await cifraByte(id, dati) : dati, cifrato: privata, daMandare: true });
  return { id, nome };
}

/** I byte in chiaro di un allegato, dal dispositivo o dal server. */
export async function apri(chi: string, id: string, privata: boolean): Promise<ArrayBuffer> {
  const qui = await locale(chi, id);
  if (qui) return qui.cifrato ? apriByte(id, qui.dati) : qui.dati;
  const dati = await api.scaricaFile(id);
  if (privata) {
    if (!app.sbloccato) throw new Error(t('Sblocca le note private con la tua password.'));
    const chiaro = await apriByte(id, dati).catch(() => null);
    if (chiaro) {
      await copia(chi, id, { dati, cifrato: true, daMandare: false });
      return chiaro;
    }
    // Non è cifrato: è un file di una nota della classe, richiamato da una privata.
  }
  await copia(chi, id, { dati, cifrato: false, daMandare: false });
  return dati;
}

/** Un allegato incollato da un'altra nota diventa una copia di questa. Restituisce l'id da usare. */
export async function adotta(chi: string, id: string, privata: boolean, gia: ReadonlySet<string>): Promise<string> {
  if (gia.has(id) || (await locale(chi, id))?.daMandare) return id;
  const chiaro = await apri(chi, id, privata);
  const nuovo = nuovoId();
  await tieni(chi, nuovo, { dati: privata ? await cifraByte(nuovo, chiaro) : chiaro, cifrato: privata, daMandare: true });
  return nuovo;
}

/** Una nota che diventa privata: i file messi da parte in chiaro si cifrano. */
export async function cifraDaParte(chi: string, markdown: string): Promise<void> {
  for (const id of riferimenti(markdown)) {
    const qui = await locale(chi, id);
    if (qui?.daMandare && !qui.cifrato) await tieni(chi, id, { ...qui, dati: await cifraByte(id, qui.dati), cifrato: true });
  }
}

/** Prima di salvare una nota della classe: manda i file che il gruppo non ha. Restituisce il testo da salvare. */
export async function portaNellaClasse(chi: string, markdown: string, gruppo: string, gia: ReadonlySet<string>): Promise<string> {
  let testo = markdown;
  for (const id of riferimenti(markdown)) {
    if (gia.has(id)) continue;
    const qui = await locale(chi, id);
    if (qui && !qui.daMandare && qui.gruppo === gruppo) continue;
    const chiaro = await apri(chi, id, true);
    // Messo da parte e mai partito: tiene il suo id. Altrimenti (era di una nota privata) se ne fa uno nuovo.
    const da = qui?.daMandare ? id : nuovoId();
    await api.caricaFile(da, new Blob([chiaro]), gruppo);
    await copia(chi, da, { dati: chiaro, cifrato: false, daMandare: false, gruppo });
    if (da !== id) testo = cambiaRiferimento(testo, id, da);
  }
  return testo;
}

/** Manda i file cifrati di una nota personale, prima della nota che li usa. */
export async function mandaPrivati(chi: string, ids: string[]): Promise<void> {
  for (const id of ids) {
    const qui = await locale(chi, id);
    if (!qui?.daMandare || !qui.cifrato) continue;
    await api.caricaFile(id, new Blob([qui.dati]));
    await tieni(chi, id, { ...qui, daMandare: false });
  }
}

/** Butta i file messi da parte per un testo che si è deciso di non salvare. */
export async function scarta(chi: string, ids: string[]): Promise<void> {
  for (const id of ids) if ((await locale(chi, id))?.daMandare) await togli(chiave(chi, id));
}

/** Uscendo si cancella tutto; a sessione scaduta resta ciò che non è ancora partito. */
export async function dimentica(chi: string, uscita: boolean): Promise<void> {
  for (const k of await chiavi(`file:${chi}:`)) {
    if (uscita || !(await prendi<Locale>(k))?.daMandare) await togli(k);
  }
}
