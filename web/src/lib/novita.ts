// Il riquadro «Novità»: compare una volta sola per persona dopo un aggiornamento che porta qualcosa da dire.
import { t } from './i18n';

/**
 * Da riscrivere quando una versione ha novità che si vedono: poche righe, per chi usa l'app.
 * Se la versione non cambia, dopo l'aggiornamento non compare niente.
 */
export const NOVITA = {
  versione: '0.34.0',
  righe: (): string[] => [
    t('Il calendario si filtra anche per tipo di evento: su computer nel menù a sinistra, su telefono con «Filtra».'),
    t('Togli la spunta a ciò che non vuoi vedere: la scelta resta nel tuo account, su tutti i dispositivi.'),
    t('Nelle note si possono allegare foto, PDF, audio, video e altri file, fino a 25 MB l’uno.'),
    t('Appunti e cartelle si collegano agli eventi: rappresentanti e nerd da sé, gli altri lo chiedono.'),
  ],
};

/**
 * `mostra` a chi usava già l'app; `segna` (senza mostrare) a chi la apre per la prima volta,
 * che non ha niente di «nuovo» da scoprire; altrimenti nulla.
 */
export function cosaFare(letta: boolean, giaUsata: boolean): 'mostra' | 'segna' | null {
  return letta ? null : giaUsata ? 'mostra' : 'segna';
}
