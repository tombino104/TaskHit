<script lang="ts">
  // Scorrere di lato per tornare indietro, col dito o col trackpad.
  // - Dal bordo dello schermo (solo nell'app installata: nel browser il gesto c'è già) si torna sempre indietro.
  // - Dal centro, solo nelle pagine che hanno il loro «Indietro» e fuori da ciò che scorre già di lato
  //   (calendario, eventi, notifiche, tabelle larghe): lì il gesto resta loro.
  import { onMount } from 'svelte';
  import Icona from './Icona.svelte';
  import { indietroDellaPagina, partenzaLibera, LARGO_BORDO, SOGLIA } from '../striscia';
  import { trackpad } from '../scorrimento';
  import { indietro, puoTornare } from '../router.svelte';

  /** Da che lato compare la freccia e quanto è avanti (0…1). */
  let lato = $state<'sinistra' | 'destra'>('sinistra');
  let tiro = $state(0);

  /** Torna come il pulsante della pagina; senza pulsante, alla pagina di prima. */
  function torna() {
    const pulsante = indietroDellaPagina();
    if (pulsante) pulsante.click();
    else if (puoTornare()) indietro();
  }

  onMount(() => {
    const installata = matchMedia('(display-mode: standalone)').matches || (navigator as { standalone?: boolean }).standalone === true;
    let inizio: { x: number; y: number } | null = null;
    let orizzontale = false;

    const annulla = () => { inizio = null; orizzontale = false; tiro = 0; };
    const tocca = (e: TouchEvent) => {
      annulla();
      const p = e.touches[0];
      if (e.touches.length !== 1 || !p) return;
      const bordo = p.clientX < LARGO_BORDO || p.clientX > innerWidth - LARGO_BORDO;
      if (bordo ? installata && (puoTornare() || !!indietroDellaPagina()) : partenzaLibera(e.target)) inizio = { x: p.clientX, y: p.clientY };
    };
    const muovi = (e: TouchEvent) => {
      const p = e.touches[0];
      if (!inizio || !p) return;
      const dx = p.clientX - inizio.x, dy = p.clientY - inizio.y;
      if (!orizzontale) {
        // Prima si capisce se il dito va di lato: se va su o giù, la pagina scorre e il gesto finisce.
        if (Math.abs(dy) > 10 && Math.abs(dy) >= Math.abs(dx)) return annulla();
        if (Math.abs(dx) < 12) return;
        orizzontale = true;
      }
      lato = dx > 0 ? 'sinistra' : 'destra';
      tiro = Math.min(1, Math.abs(dx) / SOGLIA);
    };
    const lascia = () => {
      const basta = tiro >= 1;
      annulla();
      if (basta) torna();
    };

    // Il trackpad: due dita di lato. Calendario ed eventi lo usano già per sé (e lo fermano prima).
    const conta = trackpad();
    let pausa: ReturnType<typeof setTimeout> | undefined;
    const ruota = (e: WheelEvent) => {
      if (e.defaultPrevented || e.ctrlKey || Math.abs(e.deltaX) <= Math.abs(e.deltaY) * 1.5) return;
      if (!indietroDellaPagina() || !partenzaLibera(e.target)) return;
      e.preventDefault();
      clearTimeout(pausa);
      pausa = setTimeout(conta.fermo, 250);
      if (conta.passo(e.deltaX)) torna();
    };

    addEventListener('touchstart', tocca, { passive: true });
    addEventListener('touchmove', muovi, { passive: true });
    addEventListener('touchend', lascia);
    addEventListener('touchcancel', annulla);
    addEventListener('wheel', ruota, { passive: false });
    return () => {
      clearTimeout(pausa);
      removeEventListener('touchstart', tocca);
      removeEventListener('touchmove', muovi);
      removeEventListener('touchend', lascia);
      removeEventListener('touchcancel', annulla);
      removeEventListener('wheel', ruota);
    };
  });
</script>

{#if tiro > 0}
  <div class="freccia {lato}" class:pronta={tiro >= 1} style:--tiro={tiro} aria-hidden="true">
    <Icona nome="sinistra" size={22} />
  </div>
{/if}

<style>
  .freccia {
    position: fixed; z-index: 40; top: 50%; display: grid; place-items: center; width: 44px; height: 44px; margin-top: -22px;
    border-radius: 50%; background: var(--superficie); color: var(--inchiostro); border: 1px solid var(--filetto);
    box-shadow: 0 4px 14px rgb(0 0 0 / .16); opacity: var(--tiro); pointer-events: none;
    transition: background .12s, color .12s;
  }
  .sinistra { left: calc(-44px + var(--tiro) * 60px); }
  .destra { right: calc(-44px + var(--tiro) * 60px); }
  .pronta { background: var(--inchiostro); color: var(--sfondo); border-color: var(--inchiostro); }
</style>
