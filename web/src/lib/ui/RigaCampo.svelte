<!-- Un campo che sta su una riga: mostra cosa c'è scritto e si apre toccandolo. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { slide } from 'svelte/transition';
  import { DURATA, ridotte } from '../anima';
  import Icona from './Icona.svelte';

  let { nome, valore, aperta = $bindable(false), children }: { nome: string; valore: string; aperta?: boolean; children: Snippet } = $props();
  const id = $props.id();
</script>

<div class="riga-campo">
  <button type="button" aria-expanded={aperta} aria-controls={id} onclick={() => (aperta = !aperta)}>
    <span class="nome">{nome}</span>
    <span class="valore">{valore}</span>
    <span class="verso" class:giu={aperta}><Icona nome="destra" size={16} /></span>
  </button>
  <div {id}>
    {#if aperta}<div class="dentro" transition:slide={{ duration: ridotte() ? 0 : DURATA }}>{@render children()}</div>{/if}
  </div>
</div>

<style>
  .riga-campo { border-bottom: 1px solid var(--filetto); }
  button { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 52px; text-align: left; }
  .nome { flex: none; font-size: var(--t-m); }
  .valore { flex: 1; min-width: 0; text-align: right; font-size: var(--t-m); color: var(--inchiostro-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .verso { display: flex; color: var(--attenuato); }
  .giu { rotate: 90deg; }
  @media (prefers-reduced-motion: no-preference) { .verso { transition: rotate .22s ease; } }
  .dentro { padding: 4px 0 16px; }
</style>
