// Plugin a tre livelli: disponibili sul server (admin), accesi in classe (rappresentanti), nascosti per sé.
import type { Gruppo, IdPlugin, Me, Meta } from './api';
import { gruppiPerAnnunci } from './annunci';

type Dati = Pick<Meta, 'plugins' | 'groups'> | null | undefined;

/** Messo a disposizione dall'admin. Le copie salvate da versioni vecchie non conoscono i plugin nuovi. */
export const disponibile = (meta: Dati, p: IdPlugin): boolean => meta?.plugins[p]?.instance ?? false;

/** Acceso in quella classe; senza `classes` è una copia vecchia, dove il grafico valeva per tutti. */
export function accesoIn(meta: Dati, p: IdPlugin, classe: string): boolean {
  const stato = meta?.plugins[p];
  return !!stato?.instance && (stato.classes?.includes(classe) ?? p === 'grafico');
}

/** Lo vede chi guarda: acceso in una sua classe e non nascosto. */
export function visibile(meta: Dati, p: IdPlugin): boolean {
  const stato = meta?.plugins[p];
  return !!stato?.instance && stato.user && (stato.classes ? stato.classes.length > 0 : p === 'grafico');
}

const classeDi = (g: Gruppo): string | null => (g.kind === 'classe' ? g.id : g.parent_id);

/** I gruppi in cui un rappresentante può aprire i turni di interrogazione. */
export const gruppiPerTurni = (utente: Pick<Me, 'role'> | null | undefined, meta: Dati): Gruppo[] =>
  gruppiPerAnnunci(utente, meta).filter((g) => accesoIn(meta, 'turni', classeDi(g) ?? ''));
