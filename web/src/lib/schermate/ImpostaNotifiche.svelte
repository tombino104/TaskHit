<!-- Le notifiche di questo dispositivo, in una pagina loro. -->
<script lang="ts">
  import { t } from '../i18n';
  import Icona from '../ui/Icona.svelte';
  import Notifiche from '../ui/Notifiche.svelte';
</script>

<div class="schermata con-menu">
  <a href="#/profilo" class="torna"><Icona nome="sinistra" size={20} />{t('Profilo')}</a>
  <h1 class="titolo sottolineato">{t('Notifiche')}</h1>
  <Notifiche />
</div>

<style>
  .titolo { margin-top: -8px; }
</style>
