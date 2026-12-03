// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.25.0',
  righe: (): string[] => [
    t('Gli annunci ora stanno in Bacheca: foglietti appesi, da timbrare con «Presa visione».'),
    t('Nell’Inbox puoi svuotare le notifiche, e «Da approvare» è una scheda della stessa pagina.'),
    t('Aprendo un evento le sue notifiche risultano lette.'),
    t('Se la classe usa le interrogazioni a turno, ti prenoti dall’evento o dal riquadro in Oggi.'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
