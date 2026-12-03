// Quali notifiche si considerano lette aprendo un evento.
import type { Notifica, Turni } from './api';

/**
 * Le notizie non lette sull'evento aperto. La notizia di un giro di turni vale per tutte le sue date;
 * le richieste da approvare restano finché non si decide.
 */
export function daLeggere(notifiche: Notifica[], evento: { id: string; turns?: Turni | null }): Notifica[] {
  const giro = new Set(evento.turns?.dates.map((d) => d.event_id));
  return notifiche.filter((n) => !n.read && n.kind !== 'proposal' && n.event_id !== null
    && (n.event_id === evento.id || (!!n.payload.turns && giro.has(n.event_id))));
}
