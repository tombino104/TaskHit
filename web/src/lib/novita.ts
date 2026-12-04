// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.28.0',
  righe: (): string[] => [
    t('Su computer, nel menù a sinistra, trovi «Crea» e «Cerca».'),
    t('La frase in cima a Oggi dice subito quante verifiche hai.'),
    t('Nel mese tocca una materia sotto il calendario per vedere solo le sue linee; in settimana, se tanti eventi iniziano insieme, «+ altri» apre il giorno.'),
    t('Le notifiche hanno una pagina loro, dal profilo, e «La mia classe» ora si chiama «Compagni di classe».'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
