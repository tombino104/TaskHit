<script lang="ts">
  import { t } from '../i18n';
  // Nell'app installata il browser non offre il gesto «tira per ricaricare»: lo facciamo qui.
  // Dentro il browser resta il suo, così non se ne attivano due.
  import { onMount } from 'svelte';
  import Icona from './Icona.svelte';
  import { ricaricaApp } from '../ricarica';

  /** Quanto bisogna trascinare l'indicatore (metà del movimento del dito). */
  const SOGLIA = 70;
  const MASSIMO = 100;

  let tirata = $state(0);
  let occupato = $state(false);

  /** Il tocco parte da un elemento che deve ancora risalire, da una finestra o da qualcosa da trascinare. */
  function altrove(partenza: EventTarget | null): boolean {
    let el = partenza instanceof Element ? partenza : null;
    if (el?.closest('dialog, textarea, .presa')) return true;
    for (; el && el !== document.body && el !== document.documentElement; el = el.parentElement) if (el.scrollTop > 0) return true;
    return false;
  }

  onMount(() => {
    const installata = matchMedia('(display-mode: standalone)').matches || (navigator as { standalone?: boolean }).standalone === true;
    if (!installata) return;
    document.documentElement.style.overscrollBehaviorY = 'contain';
    let inizio: { x: number; y: number } | null = null;
    const annulla = () => { inizio = null; tirata = 0; };
    const tocca = (e: TouchEvent) => {
      const p = e.touches[0];
      annulla();
      if (!occupato && e.touches.length === 1 && p && scrollY <= 0 && !altrove(e.target)) inizio = { x: p.clientX, y: p.clientY };
    };
    const muovi = (e: TouchEvent) => {
      const p = e.touches[0];
      if (!inizio || !p) return;
      const dx = Math.abs(p.clientX - inizio.x), dy = p.clientY - inizio.y;
      // Un movimento di lato o verso l'alto è un altro gesto: si lascia stare fino al prossimo tocco.
      if (e.touches.length > 1 || scrollY > 0 || (!tirata && (dy < 0 || dx > dy) && Math.max(dx, Math.abs(dy)) > 10)) return annulla();
      if (dy <= 10) { tirata = 0; return; }
      if (e.cancelable) e.preventDefault();
      tirata = Math.min((dy - 10) / 2, MASSIMO);
    };
    const lascia = async () => {
      const basta = tirata >= SOGLIA;
      annulla();
      if (!basta) return;
      occupato = true;
      try { await ricaricaApp(); } finally { occupato = false; }
    };
    addEventListener('touchstart', tocca, { passive: true });
    addEventListener('touchmove', muovi, { passive: false });
    addEventListener('touchend', lascia);
    addEventListener('touchcancel', annulla);
    return () => {
      removeEventListener('touchstart', tocca);
      removeEventListener('touchmove', muovi);
      removeEventListener('touchend', lascia);
      removeEventListener('touchcancel', annulla);
    };
  });
</script>

{#if tirata || occupato}
  <div class="indicatore" class:pronto={occupato || tirata >= SOGLIA} style:transform="translateY({occupato ? SOGLIA : tirata}px)" style:opacity={occupato ? 1 : Math.min(tirata / SOGLIA, 1)}>
    <span class="giro" class:gira={occupato} style:rotate="{occupato ? 0 : tirata * 4}deg"><Icona nome="aggiorna" size={22} spessore={1.8} /></span>
    {#if occupato}<span class="nascosto" role="status">{t('Ricarico…')}</span>{/if}
  </div>
{/if}

<style>
  .indicatore { position: fixed; z-index: 25; top: calc(env(safe-area-inset-top) - 44px); left: calc(50% - 21px); width: 42px; height: 42px; display: flex; align-items: center; justify-content: center; border-radius: 50%; background: var(--superficie); border: 1px solid var(--filetto); color: var(--attenuato); box-shadow: 0 3px 10px rgba(0, 0, 0, .18); pointer-events: none; }
  .indicatore.pronto { background: var(--inchiostro); color: var(--sfondo); }
  .giro { display: flex; }
  @media (prefers-reduced-motion: no-preference) { .gira { animation: gira .8s linear infinite; } }
  @keyframes gira { to { transform: rotate(360deg); } }
</style>
