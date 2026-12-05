import '@fontsource/instrument-serif/400.css';
import '@fontsource/instrument-serif/400-italic.css';
import '@fontsource/geist/400.css';
import '@fontsource/geist/500.css';
import '@fontsource/geist/600.css';
import '@fontsource/geist-mono/400.css';
import '@fontsource/geist-mono/500.css';
import './app.css';
import { mount } from 'svelte';
import { preparaLingua } from './lib/i18n';
import { tieniAggiornata } from './lib/aggiornamento';
import { scordaLeNote } from './lib/via-le-note';

tieniAggiornata();
scordaLeNote();

// L'interfaccia si carica dopo la lingua: così anche i testi preparati all'avvio sono tradotti.
// Qui sopra non si importa nulla che abbia testi propri (eventi, date, notifiche): resterebbero in italiano.
preparaLingua()
  .then(() => Promise.all([import('./App.svelte'), import('./lib/notifiche.svelte')]))
  .then(([{ default: App }, { ascoltaTocchi }]) => {
    ascoltaTocchi();
    const radice = document.getElementById('app')!;
    radice.replaceChildren();
    mount(App, { target: radice });
  });
