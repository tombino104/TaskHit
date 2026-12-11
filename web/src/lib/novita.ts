// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.39.0',
  righe: (): string[] => [
    t('Ogni evento ha il suo riquadro «Appunti»: li scrivi e li vedi solo tu.'),
    t('La frase di «Oggi» nomina la prossima verifica.'),
    t('Su computer «Oggi» ha due colonne: orario, grafico e materie di domani a sinistra, eventi a destra.'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
