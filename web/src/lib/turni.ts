// I giri di turni ancora aperti, uno per riga, per chi deve scegliere o vuole cambiare data.
import type { Evento } from './events';

export interface Giro {
  id: string;
  /** L'evento da aprire: la propria data, oppure la prima con un posto libero. */
  evento: Evento;
  /** La data in cui si è prenotati. */
  mio?: Evento;
  pieno: boolean;
}

export function turniAperti(eventi: Evento[], adesso: Date): Giro[] {
  const ora = adesso.getTime() / 1000;
  const giri = new Map<string, Evento[]>();
  for (const e of eventi) {
    if (!e.turns || e.starts_at <= ora || (e.turns.closes_at !== null && e.turns.closes_at <= ora)) continue;
    const date = giri.get(e.turns.round_id);
    if (date) date.push(e); else giri.set(e.turns.round_id, [e]);
  }
  return [...giri].map(([id, date]) => {
    date.sort((a, b) => a.starts_at - b.starts_at);
    const mio = date.find((e) => e.turns!.mine === e.id);
    const libera = date.find((e) => e.turns!.booked.length < e.turns!.seats);
    return { id, evento: mio ?? libera ?? date[0]!, mio, pieno: !libera };
  // Prima quelli in cui si deve ancora scegliere.
  }).sort((a, b) => Number(!!a.mio) - Number(!!b.mio) || a.evento.starts_at - b.evento.starts_at);
}
