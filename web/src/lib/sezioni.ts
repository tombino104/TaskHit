// Sezioni personali: materie che vede solo chi le crea, per i suoi eventi privati (corsi, attività).
// Stanno nel profilo cifrato: il server non ne conosce nemmeno il nome.
import type { Materia } from './api';
import { t } from './i18n';

export const MASSIMO_SEZIONI = 30;
export type Sezione = Pick<Materia, 'id' | 'name' | 'color'>;

/** La lista con la voce aggiunta, o sostituita se l'id c'è già. */
export function conSezione(lista: Sezione[], voce: Sezione): Sezione[] {
  const nome = voce.name.trim();
  if (!nome) throw new Error(t('Scrivi un nome.'));
  const altre = lista.filter((s) => s.id !== voce.id);
  if (altre.some((s) => s.name.toLowerCase() === nome.toLowerCase())) throw new Error(t('Hai già una sezione con questo nome.'));
  if (altre.length >= MASSIMO_SEZIONI) throw new Error(t('Puoi creare al massimo {n} sezioni.', { n: MASSIMO_SEZIONI }));
  const nuova = { ...voce, name: nome };
  return altre.length === lista.length ? [...lista, nuova] : lista.map((s) => (s.id === voce.id ? nuova : s));
}

/** Le materie della classe seguite dalle proprie sezioni, segnate come tali. */
export const conLeMie = (materie: Materia[], mie: Sezione[]): Materia[] =>
  [...materie.filter((m) => !m.mia), ...mie.map((s) => ({ id: s.id, name: s.name, color: s.color, mia: true }))];
