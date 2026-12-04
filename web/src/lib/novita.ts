// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.31.0',
  righe: (): string[] => [
    t('Ci sono le Note: appunti della classe per materia, scritti in markdown con un editor a pulsanti.'),
    t('Le note «Solo per me» sono cifrate e si leggono e scrivono anche senza collegamento.'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
