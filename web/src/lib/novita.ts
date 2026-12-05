// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.37.0',
  righe: (): string[] => [
    t('Agli eventi si aggiungono link a slide, documenti, video e altre pagine.'),
    t('La sezione «Note» è stata tolta: note e allegati sono stati cancellati dal server.'),
    t('Il calendario si filtra anche per tipo di evento: su computer nel menù a sinistra, su telefono con «Filtra».'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
