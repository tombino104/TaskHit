// Il modello degli eventi dell'interfaccia e le funzioni pure che lo trasformano.
import { t } from './i18n';
import { testoLink } from './link';
import type { Campi, EventoServer, Fotografia, Gruppo, Meta, Modifiche, Ruolo, Turni, VoceStoria } from './api';
import { chiave, chiaveDi, daSecondi, indiceGiorno, dataBreve, dataLunga, meseBreve, momento, nomeGiorno, maiuscola, ora, orario, piuGiorni } from './dates';

/** Un evento pronto da mostrare: per quelli privati i campi arrivano dalla decifratura. */
export interface Evento extends Campi {
  id: string; privato: boolean; rev: number; owner_id: string; group_id: string | null; subject_id: string | null;
  created_at: number; updated_at: number; created_by: EventoServer['created_by']; updated_by: EventoServer['updated_by'];
  approved_by: string | null; proposed: boolean;
  /** Quando sarà pubblicato: finché c'è, l'evento lo vedono solo i rappresentanti. */
  publish_at?: number | null;
  /** Lega le date di un evento ricorrente. */
  serie?: string | null;
  turns?: Turni | null;
  /** Creato sul dispositivo e non ancora arrivato al server; `errore` se il server l'ha rifiutato. */
  attesa?: { errore: string | null };
}

/** Dentro il contenuto cifrato di un evento privato ci può stare anche la serie. */
export type CampiPrivati = Campi & { serie?: string };

/** Le altre date di un evento ricorrente che vengono dopo questa, in ordine. */
export const seguenti = (eventi: Evento[], e: Evento): Evento[] => (e.serie
  ? eventi.filter((x) => x.serie === e.serie && x.id !== e.id && x.privato === e.privato && x.group_id === e.group_id && x.starts_at >= e.starts_at)
    .sort((a, b) => a.starts_at - b.starts_at)
  : []);

/** Un evento che la classe non vede ancora, e perché; vuoto per tutti gli altri. */
export function statoEvento(e: Pick<Evento, 'attesa' | 'publish_at'>): string {
  if (e.attesa) return e.attesa.errore === null ? t('In attesa di invio') : t('Non inviato');
  return e.publish_at ? t('Programmato · esce il {quando}', { quando: momento(e.publish_at) }) : '';
}

export type Visibilita = 'tutti' | 'pubblici' | 'privati';
/** Ciò che non si vuole vedere: tipi e materie elencati qui sono nascosti. Liste vuote = si vede tutto. */
export interface Filtri { tipi: string[]; materie: string[]; visibilita: Visibilita }
export const SENZA_FILTRI: Filtri = { tipi: [], materie: [], visibilita: 'tutti' };

/** Quante cose si stanno nascondendo. Con `meta` non contano materie e tipi che non esistono più. */
export function filtriAttivi(f: Filtri, meta?: Pick<Meta, 'tags' | 'labels'> | null): number {
  const esistono = (ids: string[], voci?: { id: string }[]) => (voci ? ids.filter((id) => voci.some((v) => v.id === id)) : ids).length;
  return esistono(f.tipi, meta?.labels) + esistono(f.materie, meta?.tags) + (f.visibilita === 'tutti' ? 0 : 1);
}

/** Gli eventi senza materia o senza tipo non si possono nascondere da quella voce. */
export function filtra(eventi: Evento[], f: Filtri): Evento[] {
  return eventi.filter((e) =>
    !(e.label_id && f.tipi.includes(e.label_id)) &&
    !(e.tag_id && f.materie.includes(e.tag_id)) &&
    (f.visibilita === 'tutti' || (f.visibilita === 'privati') === e.privato));
}

/** Gli eventi subito prima e subito dopo quello aperto, in ordine di data, fra quelli che i filtri mostrano. */
export function accanto(eventi: Evento[], f: Filtri, id: string): { prima?: Evento; dopo?: Evento } {
  const visibili = new Set(filtra(eventi, f));
  const fila = eventi.filter((e) => e.id === id || visibili.has(e))
    .sort((a, b) => a.starts_at - b.starts_at || a.title.localeCompare(b.title) || a.id.localeCompare(b.id));
  const i = fila.findIndex((e) => e.id === id);
  return i < 0 ? {} : { prima: fila[i - 1], dopo: fila[i + 1] };
}

/** Aggiunge o toglie un valore da una lista. */
export const commuta = <T>(lista: T[], v: T): T[] => (lista.includes(v) ? lista.filter((x) => x !== v) : [...lista, v]);

type Durata = Pick<Campi, 'starts_at' | 'ends_at'>;

/** Un evento di più giorni dura al massimo questo: lo controlla anche il server. */
export const MASSIMO_GIORNI = 120;

/** Giorni interi (vacanze, stage): dalle 00:00 del primo alle 23:59 dell'ultimo. */
export const interoGiorno = (e: Durata): boolean => e.ends_at !== null && ora(e.starts_at) === '00:00' && ora(e.ends_at) === '23:59';

/** I giorni occupati, dal primo all'ultimo. */
export function giorniDi(e: Durata): string[] {
  const primo = chiaveDi(e.starts_at);
  const ultimo = e.ends_at === null ? primo : chiaveDi(e.ends_at);
  const out = [primo];
  for (let d = daSecondi(e.starts_at); out.at(-1)! < ultimo && out.length <= MASSIMO_GIORNI; ) {
    d = piuGiorni(d, 1);
    out.push(chiave(d));
  }
  return out;
}

const giornoMese = (s: number) => `${daSecondi(s).getDate()} ${meseBreve(daSecondi(s))}`;
/** "Dal 23 dic al 6 gen"; vuoto per un evento di un giorno solo. */
export const periodo = (e: Durata): string =>
  e.ends_at !== null && chiaveDi(e.starts_at) !== chiaveDi(e.ends_at) ? t('Dal {da} al {a}', { da: giornoMese(e.starts_at), a: giornoMese(e.ends_at) }) : '';

/** Quando succede, senza la data di un evento di un giorno: "08:00–09:00", "Tutto il giorno", "Dal 23 dic al 6 gen". */
export const quandoOrario = (e: Durata): string => periodo(e) || (interoGiorno(e) ? t('Tutto il giorno') : orario(e.starts_at, e.ends_at));

/** Raggruppa per giorno, in ordine di orario: un evento di più giorni compare in ognuno. */
export function perGiorno(eventi: Evento[]): Map<string, Evento[]> {
  const out = new Map<string, Evento[]>();
  for (const e of [...eventi].sort((a, b) => a.starts_at - b.starts_at)) {
    for (const k of giorniDi(e)) {
      const lista = out.get(k);
      if (lista) lista.push(e); else out.set(k, [e]);
    }
  }
  return out;
}

/** Si disegna come una linea continua: dura più giorni, oppure occupa il giorno (vacanze, stage). */
export const aFascia = (meta: Meta | null, e: Durata & { label_id: string | null }): boolean =>
  aCasa(meta, e) || (e.ends_at !== null && chiaveDi(e.starts_at) !== chiaveDi(e.ends_at));

/** Il pezzo di un evento dentro una settimana: colonne `da`–`a` (0 = lunedì) sulla riga `riga`. */
export interface Fascia { evento: Evento; da: number; a: number; riga: number; inizia: boolean; finisce: boolean }

/**
 * Le linee di una settimana, data come sette chiavi di giorno. Gli eventi che si sovrappongono vanno
 * su righe diverse, i più vecchi e lunghi in alto.
 */
export function fasce(eventi: Evento[], settimana: string[]): Fascia[] {
  const [primo, ultimo] = [settimana[0]!, settimana.at(-1)!];
  const dentro = eventi
    .map((evento) => ({ evento, giorni: giorniDi(evento) }))
    .filter(({ giorni }) => giorni[0]! <= ultimo && giorni.at(-1)! >= primo)
    .sort((x, y) => x.evento.starts_at - y.evento.starts_at || y.giorni.length - x.giorni.length || x.evento.id.localeCompare(y.evento.id));
  const occupate: number[] = []; // per ogni riga, l'ultima colonna presa
  return dentro.map(({ evento, giorni }) => {
    const inizia = giorni[0]! >= primo;
    const finisce = giorni.at(-1)! <= ultimo;
    const da = inizia ? settimana.indexOf(giorni[0]!) : 0;
    const a = finisce ? settimana.indexOf(giorni.at(-1)!) : settimana.length - 1;
    let riga = occupate.findIndex((fine) => fine < da);
    if (riga < 0) riga = occupate.length;
    occupate[riga] = a;
    return { evento, da, a, riga, inizia, finisce };
  });
}

/** Corsi, a scuola o fuori: nel grafico hanno un colore loro. */
export const eCorso = (meta: Meta | null, e: { label_id: string | null }): boolean => /^Corso/.test(tipoDi(meta, e.label_id)?.name ?? '');
/** Le tre parti di una colonna del grafico: i corsi a sé, il resto diviso tra pubblici e privati. */
export function parti(meta: Meta | null, eventi: Pick<Evento, 'label_id' | 'privato'>[]): { pubblici: number; privati: number; corsi: number } {
  const altri = eventi.filter((e) => !eCorso(meta, e));
  const privati = altri.filter((e) => e.privato).length;
  return { pubblici: altri.length - privati, privati, corsi: eventi.length - altri.length };
}

/** Vacanze, ponti, stage: giorni in cui non si mettono verifiche. */
export const aCasa = (meta: Meta | null, e: { label_id: string | null }): boolean => !!tipoDi(meta, e.label_id)?.days_off;
/** I giorni occupati da vacanze e simili, per segnarli sul calendario. */
/** Carico di studio: vacanze e stage no, e nemmeno i tipi che la classe ha tolto dal grafico. */
export const pesaNelGrafico = (meta: Meta | null, e: { label_id: string | null }): boolean =>
  !aCasa(meta, e) && tipoDi(meta, e.label_id)?.in_chart !== false;
export const giorniACasa = (eventi: Evento[], meta: Meta | null): Set<string> => new Set(eventi.filter((e) => aCasa(meta, e)).flatMap(giorniDi));
/** Verifiche e interrogazioni: quelle per cui conta trovare un giorno libero. */
export const eProva = (meta: Meta | null, labelId: string | null): boolean => /^(Verifica|Interrogazione)/.test(tipoDi(meta, labelId)?.name ?? '');

/**
 * Le verifiche e le interrogazioni della settimana che mostra l'orario, da oggi in poi, per giorno
 * (0 = lunedì). La domenica si guarda già la settimana dopo.
 */
export function proveInSettimana(eventi: Evento[], meta: Meta | null, adesso: Date): Map<number, Evento[]> {
  const da = indiceGiorno(adesso) === 6 ? 1 : 0;
  const lun = piuGiorni(adesso, da ? 1 : -indiceGiorno(adesso));
  const giorni = perGiorno(eventi.filter((e) => eProva(meta, e.label_id) && !aCasa(meta, e)));
  const out = new Map<number, Evento[]>();
  for (let i = 0; i < 6; i++) {
    const d = piuGiorni(lun, i);
    if (chiave(d) < chiave(adesso)) continue;
    const delGiorno = giorni.get(chiave(d));
    if (delGiorno?.length) out.set(i, delGiorno);
  }
  return out;
}

/**
 * Cosa occupa già un giorno scelto per un evento di `gruppo` (`null` = privato): i periodi a casa
 * e le altre verifiche o interrogazioni.
 */
export function impegniDel(eventi: Evento[], meta: Meta | null, giorno: string, gruppo: Gruppo | null, escluso?: string) {
  const delGiorno = eventi.filter((e) => e.id !== escluso && giorniDi(e).includes(giorno)
    && (!gruppo || e.privato || e.group_id === gruppo.id || e.group_id === gruppo.parent_id));
  return { casa: delGiorno.filter((e) => aCasa(meta, e)), prove: delGiorno.filter((e) => eProva(meta, e.label_id)) };
}

export const materiaDi = (meta: Meta | null, id: string | null) => meta?.tags.find((t) => t.id === id);
export const tipoDi = (meta: Meta | null, id: string | null) => meta?.labels.find((t) => t.id === id);
export const colore = (meta: Meta | null, tagId: string | null): string => materiaDi(meta, tagId)?.color ?? 'var(--attenuato)';

/** Il colore di una linea sottile: un poco verso l'inchiostro, così il giallo si vede anche sul chiaro. */
export const tratto = (c: string): string => `color-mix(in srgb, ${c} 78%, var(--inchiostro))`;

/** "Verifica teorica", "Corso extrascolastico", "Interrogazione". */
export function nomeTipo(meta: Meta | null, labelId: string | null, sub: string | null): string {
  const tipo = tipoDi(meta, labelId);
  if (!tipo) return t('Evento');
  if (sub === 'recupero') return t('{tipo} di recupero', { tipo: t(tipo.name) });
  return sub ? t('{tipo} {modo}', { tipo: t(tipo.name), modo: t(sub) }) : t(tipo.name);
}

/** "Scritta", "Pratica", "Di recupero". */
export const nomeModo = (sub: string): string => (sub === 'recupero' ? t('Di recupero') : t(sub.charAt(0).toUpperCase() + sub.slice(1)));

/** "Matematica · Verifica teorica" */
export function riassunto(meta: Meta | null, e: Pick<Campi, 'tag_id' | 'label_id' | 'sub_kind'>): string {
  return [materiaDi(meta, e.tag_id)?.name, nomeTipo(meta, e.label_id, e.sub_kind)].filter(Boolean).join(' · ');
}

export const gruppoDi = (meta: Meta | null, id: string | null): Gruppo | undefined => meta?.groups.find((g) => g.id === id);
export const etichettaGruppo = (g: Gruppo | undefined): string => (!g ? t('Gruppo') : g.kind === 'classe' ? t('Classe {nome}', { nome: g.name }) : g.work ? g.name : t('Gruppo {nome}', { nome: g.name }));

/** La persona a cui si riferisce un evento pubblico; vuoto se vale per tutto il gruppo (o non è più nel gruppo). */
export const nomeSoggetto = (meta: Meta | null, e: { group_id: string | null; subject_id?: string | null }): string =>
  (e.subject_id && gruppoDi(meta, e.group_id)?.members.find((m) => m.id === e.subject_id)?.name) || '';

/** La gestione della classe; l'admin, che non ne fa parte, ha solo «Impostazioni». */
export const nomeImpostazioni = (r: Ruolo): string => (r === 'admin' ? t('Impostazioni') : t('Impostazioni classe'));

export const NOMI_RUOLO: Record<Ruolo, string> = { admin: t('Admin'), rappresentante: t('Rappresentante'), nerd: t('Nerd'), alunno: t('Alunno') };
export const puoPubblicare = (r: Ruolo): 'diretto' | 'proposta' | 'no' =>
  r === 'rappresentante' ? 'diretto' : r === 'nerd' ? 'proposta' : 'no';

export const AVVISI: { id: string; nome: string }[] = [
  { id: 'g1', nome: t('1 giorno prima') },
  { id: 'g2', nome: t('2 giorni prima') },
  { id: 'sera', nome: t('La sera prima') },
  { id: 'sett', nome: t('1 settimana prima') },
];
/**
 * A che ora suonano gli avvisi di un evento privato: il server non lo conosce, quindi li calcola il
 * dispositivo con le stesse regole di quelli pubblici (la sera prima alle 19, gli altri all'ora
 * dell'evento ma mai prima delle 7 né dopo le 21).
 */
export function orariAvvisi(inizio: number, avvisi: string[], adesso = Date.now() / 1000): number[] {
  const d = daSecondi(inizio);
  const minuti = Math.min(21 * 60, Math.max(7 * 60, d.getHours() * 60 + d.getMinutes()));
  const prima: Record<string, number> = { g1: 1, g2: 2, sett: 7, sera: 1 };
  return [...new Set(avvisi.filter((a) => a in prima).map((a) => {
    const m = a === 'sera' ? 19 * 60 : minuti;
    return Math.floor(new Date(d.getFullYear(), d.getMonth(), d.getDate() - prima[a]!, Math.floor(m / 60), m % 60).getTime() / 1000);
  }))].filter((s) => s > adesso).sort((a, b) => a - b);
}

export function testoAvvisi(avvisi: string[]): string {
  const nomi = AVVISI.filter((a) => avvisi.includes(a.id)).map((a, i) => (i ? a.nome.charAt(0).toLowerCase() + a.nome.slice(1) : a.nome));
  if (!nomi.length) return t('Nessuno');
  return nomi.length === 1 ? nomi[0]! : t('{elenco} e {ultimo}', { elenco: nomi.slice(0, -1).join(', '), ultimo: nomi.at(-1) });
}

export const iniziali = (nome: string): string => {
  const parti = nome.trim().split(/\s+/).filter(Boolean);
  const lettere = parti.length > 1 ? [parti[0]!, parti.at(-1)!].map((p) => [...p][0]) : [...(parti[0] ?? '?')].slice(0, 2);
  return lettere.join('').toUpperCase();
};

/** Colore del testo (scuro o chiaro) più leggibile sopra una tinta scelta dall'utente. */
export function testoSu(sfondo: string): string {
  if (!/^#[0-9a-fA-F]{6}$/.test(sfondo)) return '#17171B';
  const [r, g, b] = [1, 3, 5].map((i) => {
    const s = parseInt(sfondo.slice(i, i + 2), 16) / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  const l = 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
  const scuro = (l + 0.05) / (0.0091 + 0.05); // contrasto con #17171B
  const chiaro = 1.05 / (l + 0.05);
  return scuro >= chiaro ? '#17171B' : '#FFFFFF';
}

const NUMERI = [t('zero'), t('un'), t('due'), t('tre'), t('quattro'), t('cinque'), t('sei'), t('sette'), t('otto'), t('nove'), t('dieci')];
const inParole = (n: number) => NUMERI[n] ?? String(n);

/** La frase d'apertura di «Oggi»: quanti impegni ci sono e il prossimo giorno impegnativo. */
export function fraseOggi(eventi: Evento[], meta: Meta | null, adesso: Date): string {
  const giorni = perGiorno(eventi);
  const diOggi = giorni.get(chiave(adesso)) ?? [];
  const casa = diOggi.find((e) => aCasa(meta, e));
  const n = diOggi.filter((e) => !aCasa(meta, e)).length;
  const verifiche = (k: string) => (giorni.get(k) ?? []).filter((e) => tipoDi(meta, e.label_id)?.name.startsWith('Verifica')).length;
  // Le verifiche di oggi contano più di quelle dei prossimi giorni: si dicono subito.
  const v = verifiche(chiave(adesso));
  const prima = n === 0 ? (casa ? t('Oggi: {titolo}.', { titolo: casa.title }) : t('Oggi non hai impegni.'))
    : v === n ? (v === 1 ? t('Oggi hai una verifica.') : t('Oggi hai {n} verifiche.', { n: inParole(v) }))
    : v === 0 ? (n === 1 ? t('Oggi hai un impegno.') : t('Oggi hai {n} impegni.', { n: inParole(n) }))
    : v === 1 ? t('Oggi hai {n} impegni, tra cui una verifica.', { n: inParole(n) })
    : t('Oggi hai {n} impegni, tra cui {v} verifiche.', { n: inParole(n), v: inParole(v) });
  // Dopo, la prossima verifica o interrogazione, qualunque giorno sia: la più vicina, non il giorno più pieno.
  const importante = (e: Evento) => { const n = tipoDi(meta, e.label_id)?.name ?? ''; return n.startsWith('Verifica') ? 'verifica' : n.startsWith('Interrogazione') ? 'interrogazione' : null; };
  for (let i = 1; i <= 14; i++) {
    const d = piuGiorni(adesso, i);
    const e = (giorni.get(chiave(d)) ?? []).filter((x) => importante(x) && !aCasa(meta, x)).sort((x, y) => x.starts_at - y.starts_at)[0];
    if (!e) continue;
    const quando = i === 1 ? t('domani') : i <= 6 ? nomeGiorno(d) : dataLunga(d).toLowerCase();
    return `${prima} ${importante(e) === 'verifica' ? t('Prossima verifica: {titolo}, {quando}.', { titolo: e.title, quando }) : t('Prossima interrogazione: {titolo}, {quando}.', { titolo: e.title, quando })}`;
  }
  return prima;
}

/** La mezzanotte è l'inizio di un giorno intero, non un orario. */
const oraInizio = (s: number): string => (ora(s) === '00:00' ? t('Tutto il giorno') : ora(s));

/** `campo` è il nome da mostrare, `chiave` quello fisso su cui ragiona il codice. */
export interface RigaModifica { chiave: string; campo: string; prima: string; dopo: string }

/** Le differenze tra due versioni, in parole: usate da Inbox, approvazioni e cronologia. */
export function righeModifiche(meta: Meta | null, modifiche: Modifiche): RigaModifica[] {
  const out: RigaModifica[] = [];
  const aggiungi = (chiave: string, prima: string, dopo: string) => { if (prima !== dopo) out.push({ chiave, campo: t(chiave), prima, dopo }); };
  const m = modifiche as Record<string, [any, any] | undefined>;
  const persone = new Map(meta?.groups.flatMap((g) => g.members.map((p) => [p.id, p.name] as const)) ?? []);
  if (m.title) aggiungi('TITOLO', m.title[0], m.title[1]);
  if (m.starts_at) {
    const [a, b] = m.starts_at as [number, number];
    aggiungi('DATA', dataBreve(daSecondi(a)), dataBreve(daSecondi(b)));
    aggiungi('ORA', oraInizio(a), oraInizio(b));
  }
  // Se inizio e fine si spostano insieme, la durata non cambia e basta dire il nuovo orario.
  const stessaDurata = m.starts_at && m.ends_at && m.ends_at[0] !== null && m.ends_at[1] !== null
    && m.ends_at[0] - m.starts_at[0] === m.ends_at[1] - m.starts_at[1];
  if (m.ends_at && !stessaDurata) {
    const [a, b] = m.ends_at as [number | null, number | null];
    // Se cambia il giorno della fine (eventi di più giorni) l'ora non basta.
    const giorni = a !== null && b !== null && chiaveDi(a) !== chiaveDi(b);
    const fine = (s: number | null) => (s === null ? '—' : ora(s) === '23:59' ? dataBreve(daSecondi(s)) : giorni ? `${dataBreve(daSecondi(s))}, ${ora(s)}` : ora(s));
    aggiungi('FINE', fine(a), fine(b));
  }
  if (m.tag_id) aggiungi('MATERIA', materiaDi(meta, m.tag_id[0])?.name ?? '—', materiaDi(meta, m.tag_id[1])?.name ?? '—');
  if (m.label_id) aggiungi('TIPO', t(tipoDi(meta, m.label_id[0])?.name ?? '—'), t(tipoDi(meta, m.label_id[1])?.name ?? '—'));
  if (m.sub_kind) aggiungi('MODALITÀ', m.sub_kind[0] ? t(m.sub_kind[0]) : '—', m.sub_kind[1] ? t(m.sub_kind[1]) : '—');
  if (m.group_id) aggiungi('GRUPPO', gruppoDi(meta, m.group_id[0])?.name ?? '—', gruppoDi(meta, m.group_id[1])?.name ?? '—');
  if (m.subject_id) aggiungi('ALUNNO', persone.get(m.subject_id[0]) ?? '—', persone.get(m.subject_id[1]) ?? '—');
  if (m.description) aggiungi('TESTO', m.description[0] ?? '—', m.description[1] ?? '—');
  if (m.links) aggiungi('LINK', testoLink(m.links[0]), testoLink(m.links[1]));
  if (m.alerts) aggiungi('AVVISO', testoAvvisi(m.alerts[0] ?? []), testoAvvisi(m.alerts[1] ?? []));
  return out;
}

/** Le modifiche tra la versione attuale e quella proposta. */
export function differenze(prima: object, dopo: object): Modifiche {
  const a = prima as Record<string, unknown>;
  return Object.fromEntries(
    Object.entries(dopo).filter(([k, v]) => JSON.stringify(a[k] ?? null) !== JSON.stringify(v ?? null)).map(([k, v]) => [k, [a[k] ?? null, v]]),
  ) as Modifiche;
}

const FRASI: Record<string, string> = { TITOLO: t('il titolo'), DATA: t('la data'), ORA: t("l'ora"), FINE: t("l'ora di fine"), MATERIA: t('la materia'), TIPO: t('il tipo'), 'MODALITÀ': t('la modalità'), GRUPPO: t('il gruppo'), ALUNNO: t("l'alunno") };

/** "Luca Conti ha spostato l'ora da 10:00 a 08:00. Approvato da Giulia Ferri." */
export function fraseStoria(meta: Meta | null, v: VoceStoria): string {
  const chi = v.actor ?? t('Qualcuno');
  let testo: string;
  if (v.kind === 'added') testo = t("{chi} ha creato l'evento.", { chi });
  else if (v.kind === 'deleted') testo = t("{chi} ha eliminato l'evento.", { chi });
  else {
    const parti = righeModifiche(meta, v.changes ?? {}).map((r) => {
      if (r.chiave === 'TESTO') return t('ha aggiornato la descrizione');
      if (r.chiave === 'AVVISO') return t('ha cambiato gli avvisi');
      if (r.chiave === 'LINK') return t('ha aggiornato i link');
      const frase = r.chiave === 'DATA' || r.chiave === 'ORA' ? 'ha spostato {cosa} da {prima} a {dopo}' : 'ha cambiato {cosa} da {prima} a {dopo}';
      return t(frase, { cosa: FRASI[r.chiave] ?? t('un campo'), prima: r.prima, dopo: r.dopo });
    });
    testo = `${chi} ${parti.length ? parti.join(', ') : t("ha modificato l'evento")}.`;
  }
  return v.approver ? `${testo} ${t('Approvato da {nome}.', { nome: v.approver })}` : testo;
}

/** La notifica di un evento in una riga: "Matematica · Verifica teorica · Mar 24 nov, 08:00". */
export const metaNotifica = (meta: Meta | null, f: Fotografia): string =>
  `${riassunto(meta, f)} · ${dataBreve(daSecondi(f.starts_at))}${ora(f.starts_at) === '00:00' ? '' : `, ${ora(f.starts_at)}`}`;

/**
 * Quanti giorni dopo oggi si vedono in home. Vale ciò che la persona ha scelto; finché non sceglie,
 * sul computer si vedono, sul telefono solo i primi due e solo se oggi non c'è niente.
 */
export function quantiGiorniDopo(scelta: boolean | null, largo: boolean, eventiOggi: number): number {
  if (scelta ?? largo) return 6;
  return scelta === false || eventiOggi ? 0 : 2;
}
