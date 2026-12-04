<script lang="ts">
  import { frecce } from '../frecce';
  import { linguaAttiva, lingue, t } from '../i18n';
  import { cambiaLingua } from '../store.svelte';
</script>

{#if lingue().length > 1}
  <div role="radiogroup" {@attach frecce} aria-label={t('Lingua')} class="segmenti">
    {#each lingue() as l (l.id)}
      <button type="button" role="radio" lang={l.id} aria-checked={linguaAttiva() === l.id} onclick={() => cambiaLingua(l.id)}>{l.nome}</button>
    {/each}
  </div>
{/if}

<style>
  .segmenti { flex-wrap: wrap; }
  .segmenti > * { min-height: 44px; font-size: var(--t-m); }
</style>
