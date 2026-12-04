import type { Theme } from './api';

const KEY = 'th-theme-cache';
const PREF = 'th-theme-prefs';
const PREF_VECCHIA = 'th-theme-pref'; // 'system' oppure l'id di un tema

const SAFE_FONT = /^[A-Za-z0-9 \-]{1,40}$/;

export type Modo = 'chiaro' | 'scuro' | 'sistema' | 'orari';
export type Tipo = 'chiaro' | 'scuro';
/** Si sceglie un tema e, separatamente, la modalità: ogni tema ha la versione chiara e quella scura. */
export interface Preferenze { modo: Modo; tema: string }
export const PREFERENZE_BASE: Preferenze = { modo: 'sistema', tema: 'carta' };

/** Con la modalità «Orari» il tema è scuro tra le due ore scelte (anche a cavallo della mezzanotte). Restano su questo dispositivo. */
export interface Orari { scuroDa: string; scuroFino: string }
export const ORARI_BASE: Orari = { scuroDa: '20:00', scuroFino: '07:00' };
const ORARI = 'th-theme-orari';
const ORA = /^([01]\d|2[0-3]):[0-5]\d$/;
export function getOrari(): Orari {
  try {
    const o = JSON.parse(localStorage.getItem(ORARI) ?? 'null') as Partial<Orari> | null;
    return { scuroDa: o?.scuroDa && ORA.test(o.scuroDa) ? o.scuroDa : ORARI_BASE.scuroDa, scuroFino: o?.scuroFino && ORA.test(o.scuroFino) ? o.scuroFino : ORARI_BASE.scuroFino };
  } catch { return { ...ORARI_BASE }; }
}
export const setOrari = (o: Orari): void => { try { localStorage.setItem(ORARI, JSON.stringify(o)); } catch { /* storage non disponibile */ } };
const minuti = (h: string) => Number(h.slice(0, 2)) * 60 + Number(h.slice(3, 5));
export function scuroAdesso(o: Orari, adesso: Date): boolean {
  const da = minuti(o.scuroDa), fino = minuti(o.scuroFino), ora = adesso.getHours() * 60 + adesso.getMinutes();
  if (da === fino) return false;
  return da < fino ? ora >= da && ora < fino : ora >= da || ora < fino;
}

export const tipoDi = (pref: Preferenze, prefersDark: boolean, adesso: Date = new Date(), orari: Orari = getOrari()): Tipo =>
  pref.modo === 'sistema' ? (prefersDark ? 'scuro' : 'chiaro') : pref.modo === 'orari' ? (scuroAdesso(orari, adesso) ? 'scuro' : 'chiaro') : pref.modo;

let sfondoTema: string | undefined;
let tintaCima: string | null = null;
/** Solo sul telefono: sul computer la barra della finestra resta del tema. Uguale al limite di app.css. */
const telefono = (): MediaQueryList | undefined => globalThis.matchMedia?.('(max-width: 899px)');

/** Il colore che il telefono usa intorno all'app: quello del tema, o quello chiesto dalla pagina. */
function coloraCima(): void {
  const colore = (telefono()?.matches ? tintaCima : null) ?? sfondoTema;
  if (colore) document.querySelector('meta[name="theme-color"]')?.setAttribute('content', colore);
}

/** Sul telefono tinge la parte alta dello schermo; la funzione restituita rimette il colore del tema. */
export function tingiCima(colore: string): () => void {
  tintaCima = colore;
  document.documentElement.style.setProperty('--cima', colore);
  document.documentElement.classList.add('cima-tinta');
  coloraCima();
  const schermo = telefono();
  schermo?.addEventListener('change', coloraCima);
  return () => {
    schermo?.removeEventListener('change', coloraCima);
    tintaCima = null;
    document.documentElement.classList.remove('cima-tinta');
    coloraCima();
  };
}

/** I temi arrivano dal server ma sono trattati come dati: solo valori colore e nomi font sicuri finiscono nel CSS. */
export function applyTheme(t: Theme, tipo: Tipo): void {
  const root = document.documentElement.style;
  const colori = t[tipo];
  const map: Record<string, string> = {
    '--sfondo': colori.sfondo, '--superficie': colori.superficie, '--inchiostro': colori.inchiostro,
    '--inchiostro-2': colori.inchiostro2, '--attenuato': colori.attenuato, '--filetto': colori.filetto,
    '--accento': colori.accento, '--su-accento': colori.suAccento,
  };
  for (const [k, v] of Object.entries(map)) if (/^#[0-9a-fA-F]{6}$/.test(v)) root.setProperty(k, v);
  // Facoltativi: senza, vale quello di app.css, non quello del tema scelto prima.
  for (const [k, v] of [['--nuovo', colori.nuovo], ['--corsi', colori.corsi]] as const) {
    if (v && /^#[0-9a-fA-F]{6}$/.test(v)) root.setProperty(k, v); else root.removeProperty(k);
  }
  const font = (v: string | undefined, fallback: string) => (v && SAFE_FONT.test(v) ? `'${v}', ${fallback}` : undefined);
  const f = {
    '--font-titoli': font(t.font?.titoli, 'Georgia, serif'),
    '--font-testo': font(t.font?.testo, 'system-ui, sans-serif'),
    '--font-dati': font(t.font?.dati, 'ui-monospace, monospace'),
  };
  for (const [k, v] of Object.entries(f)) v ? root.setProperty(k, v) : root.removeProperty(k);
  document.documentElement.dataset.tema = t.id;
  document.documentElement.dataset.tipo = tipo;
  root.colorScheme = tipo === 'scuro' ? 'dark' : 'light';
  sfondoTema = colori.sfondo;
  coloraCima();
}

export const pickTheme = (themes: Theme[], pref: Preferenze): Theme | undefined =>
  themes.find((t) => t.id === pref.tema) ?? themes.find((t) => t.id === PREFERENZE_BASE.tema) ?? themes[0];

/** Fino alla 0.6 si sceglievano due temi, uno di giorno e uno di sera: «Notte» ora è la versione scura di «Carta». */
export function aggiornaPreferenze(salvate: { modo?: Modo; tema?: string; chiaro?: string; scuro?: string }): Preferenze {
  const modo = salvate.modo ?? PREFERENZE_BASE.modo;
  if (salvate.tema) return { modo, tema: salvate.tema };
  const nuovo = (id: string | undefined) => (id === 'notte' ? 'carta' : id);
  const giorno = nuovo(salvate.chiaro), sera = nuovo(salvate.scuro);
  const preferito = modo === 'scuro' ? sera : modo === 'chiaro' ? giorno : giorno && giorno !== PREFERENZE_BASE.tema ? giorno : sera;
  return { modo, tema: preferito ?? PREFERENZE_BASE.tema };
}

/** Le preferenze scelte su questo dispositivo; `null` se non è mai stato scelto nulla. */
export function prefsScelte(): Preferenze | null {
  try { return localStorage.getItem(PREF) ? getPrefs() : null; } catch { return null; }
}

export function getPrefs(): Preferenze {
  try {
    const salvata = localStorage.getItem(PREF);
    if (salvata) return aggiornaPreferenze(JSON.parse(salvata));
    // La primissima versione salvava un solo id di tema.
    const vecchia = localStorage.getItem(PREF_VECCHIA);
    if (vecchia && vecchia !== 'system') {
      const scura = vecchia === 'notte' || vecchia === 'lavagna';
      return aggiornaPreferenze({ modo: scura ? 'scuro' : 'chiaro', [scura ? 'scuro' : 'chiaro']: vecchia });
    }
  } catch { /* storage non disponibile */ }
  return { ...PREFERENZE_BASE };
}
export const setPrefs = (p: Preferenze): void => { try { localStorage.setItem(PREF, JSON.stringify(p)); } catch { /* storage non disponibile */ } };

export function cacheThemes(themes: Theme[]): void { try { localStorage.setItem(KEY, JSON.stringify(themes)); } catch { /* ignora */ } }
/** Scarta quello che era rimasto in memoria nel formato precedente. */
export function cachedThemes(): Theme[] {
  try { return (JSON.parse(localStorage.getItem(KEY) ?? '[]') as Theme[]).filter((t) => t.chiaro && t.scuro); } catch { return []; }
}
