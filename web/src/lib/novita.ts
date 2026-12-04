// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.25.1',
  righe: (): string[] => [
    t('In Bacheca gli annunci da vedere hanno un bordo colorato; con «Presa visione» diventano grigi.'),
    t('Nell’Inbox puoi svuotare le notifiche, e «Da approvare» è una scheda della stessa pagina.'),
    t('Aprendo un evento le sue notifiche risultano lette.'),
    t('Su computer le frecce della tastiera scorrono il calendario, e il trackpad è meno sensibile.'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
