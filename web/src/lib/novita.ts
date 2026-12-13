// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.41.0',
  righe: (): string[] => [
    t('Nell\'orario un pallino acceso segna le ore con una verifica o un\'interrogazione in settimana; sotto c\'è l\'elenco.'),
    t('Per tornare indietro basta scorrere di lato con il dito, o con due dita sul trackpad.'),
    t('Nella chat dei rappresentanti si vede quando qualcuno sta scrivendo.'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
