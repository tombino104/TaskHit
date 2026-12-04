// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.27.0',
  righe: (): string[] => [
    t('Puoi creare sezioni tue (un corso, uno sport) con nome e colore, per i tuoi eventi privati: le vedi solo tu.'),
    t('Puoi creare eventi ricorrenti: scegli i giorni della settimana e fino a quando, anche più volte a settimana.'),
    t('Il grafico della settimana è ora una curva, colorata in modo diverso per pubblici e privati, e non conta rientri, stage, vacanze e «Altro».'),
    t('In Bacheca gli annunci da vedere hanno un bordo colorato; con «Presa visione» diventano grigi.'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
