<script lang="ts">
  import { t } from '../i18n';
  import Icona from './Icona.svelte';
  import { app } from '../store.svelte';
  import { colore, etichettaGruppo, gruppoDi, materiaDi, nomeSoggetto, nomeTipo, riassunto, interoGiorno, periodo, statoEvento, type Evento } from '../events';
  import { ora } from '../dates';

  let { evento, compatta = false }: { evento: Evento; compatta?: boolean } = $props();
  const materia = $derived(materiaDi(app.meta, evento.tag_id));
  const soggetto = $derived(nomeSoggetto(app.meta, evento));
  const intero = $derived(interoGiorno(evento));
  const giorni = $derived(periodo(evento));
  const stato = $derived(statoEvento(evento));
</script>

<a href="#/evento/{evento.id}" class="tinta-materia" class:compatta class:programmato={!!evento.publish_at} class:in-attesa={!!evento.attesa} style:--materia={materia?.color}>
  <span class="orari">
    {#if intero}
      <span class="intero">{t('Tutto il giorno')}</span>
    {:else}
      <span>{ora(evento.starts_at)}</span>
      {#if evento.ends_at && !compatta}<span class="fine">{ora(evento.ends_at)}</span>{/if}
    {/if}
  </span>
  <span class="corpo">
    <span class="dato meta">
      <i class="quadratino" style:background={colore(app.meta, evento.tag_id)}></i>
      {#if compatta}
        <span>{riassunto(app.meta, evento)}</span>
      {:else}
        {#if materia}<span>{materia.name}</span><span>·</span>{/if}
        <span>{nomeTipo(app.meta, evento.label_id, evento.sub_kind)}</span>
      {/if}
    </span>
    <span class="nome">{evento.title}</span>
    {#if stato}<span class="chi stato"><Icona nome={evento.attesa ? 'carica' : 'orologio'} size={14} />{stato}</span>{/if}
    {#if evento.turns?.mine === evento.id}<span class="chi stato"><Icona nome="profilo" size={14} />{t('Tocca a te')}</span>{/if}
    {#if giorni}<span class="chi">{giorni}</span>{/if}
    {#if soggetto}
      <span class="chi per"><Icona nome="profilo" size={14} />{t('Per {nome}', { nome: soggetto })}</span>
    {/if}
    {#if !compatta}
      <span class="chi">
        <!-- Il simbolo dice se è pubblico o privato; la parola resta per chi usa un lettore di schermo. -->
        <Icona nome={evento.privato ? 'lucchetto' : 'globo'} size={14} />
        <span class="nascosto">{evento.privato ? t('Privato') : t('Pubblico')}</span>
        {evento.privato ? t('Solo tu') : etichettaGruppo(gruppoDi(app.meta, evento.group_id))}
        {#if evento.proposed}{t('· modifica in attesa')}{/if}
      </span>
    {/if}
  </span>
</a>

<style>
  a { display: grid; grid-template-columns: 54px minmax(0, 1fr); gap: 12px; margin-top: 8px; padding: 12px 12px 12px 10px; border-left: 4px solid var(--materia, var(--filetto)); }
  a.compatta { grid-template-columns: 50px minmax(0, 1fr); padding-block: 10px; }
  .orari { display: flex; flex-direction: column; font-family: var(--font-dati); font-size: var(--t-s); padding-top: 2px; }
  .corpo { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .compatta .corpo { gap: 4px; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 6px; letter-spacing: .06em; }
  .nome { font-family: var(--font-titoli); font-size: var(--t-3xl); line-height: 1.05; overflow-wrap: break-word; hyphens: manual; }
  .compatta .nome { font-size: var(--t-2xl); line-height: 1.1; }
  .chi { display: flex; align-items: center; gap: 4px; font-size: var(--t-s); color: var(--inchiostro-2); }
  .per, .stato { color: var(--inchiostro); font-weight: 600; }
  /* Non ancora visibile alla classe: contorno tratteggiato se programmato, punteggiato se deve ancora partire. */
  a.in-attesa { border-left-style: dotted; outline: 1.5px dotted var(--attenuato); outline-offset: -1.5px; }
  a.programmato { border-left-style: dashed; outline: 1.5px dashed var(--inchiostro-2); outline-offset: -1.5px; }
  .fine { color: var(--inchiostro-2); }
  .intero { font-family: var(--font-testo); font-size: var(--t-xs); line-height: 1.25; color: var(--inchiostro-2); }
</style>
