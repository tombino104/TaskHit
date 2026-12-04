<script lang="ts" module>
  // Icone a linea, disegnate nel codice: nessuna dipendenza e nessuna richiesta esterna.
  const ICONE = {
    graffetta: '<path d="M20 11.500l-7.800 7.800a5 5 0 0 1-7.100-7.100l8.500-8.500a3.400 3.400 0 0 1 4.800 4.800l-8.500 8.500a1.700 1.700 0 0 1-2.400-2.400L15 7"/>',
    scaricare: '<path d="M12 4v12M7 11l5 5 5-5M5 20h14"/>',
    elenco: '<path d="M9.5 7h11M9.5 12h11M9.5 17h11M4.5 7h.01M4.5 12h.01M4.5 17h.01"/>',
    numerato: '<path d="M10 7h10.5M10 12h10.5M10 17h10.5M3.500 6l1.700-1v5M3.500 15.500c0-1.800 3-1.700 3 0 0 1.200-3 2.300-3 3.500h3.200"/>',
    compiti: '<path d="M3.500 4.500h7v7h-7zM5 8l1.500 1.500L9.200 6.500M14 8h6.500M3.500 14.500h7v6h-7zM14 17.500h6.500"/>',
    rientra: '<path d="M4 5h16M11 10h9M11 14h9M4 19h16M4 9l4 3-4 3"/>',
    sporgi: '<path d="M4 5h16M11 10h9M11 14h9M4 19h16M8 9l-4 3 4 3"/>',
    tabella: '<path d="M3.500 5h17v14h-17zM3.500 10h17M3.500 14.500h17M12 5v14"/>',
    riquadro: '<path d="M3.500 5h17v14h-17zM7.500 5v14M11 10h6M11 14h4"/>',
    tastiera: '<path d="M3.500 4h17v10h-17zM7 7.500h.01M12 7.500h.01M17 7.500h.01M8 11h8M9 17.500l3 3 3-3"/>',
    collega: '<path d="M10 14a4 4 0 0 0 6 .5l3-3a4 4 0 0 0-5.700-5.700L12 7M14 10a4 4 0 0 0-6-.5l-3 3a4 4 0 0 0 5.700 5.700L12 17"/>',
    codice: '<path d="M8 7l-5 5 5 5M16 7l5 5-5 5"/>',
    linea: '<path d="M3 12h18M8 6h8M8 18h8"/>',
    gomma: '<path d="M9 19h11M14.500 4.500l5 5-8.500 9.500H8l-4-4zM9.500 9.500l5.500 5.500"/>',
    evidenzia: '<path d="M4 20.500h16M8 16.500l.8-3.800 8-8 3 3-8 8z"/>',
    nota: '<path d="M6 3.5h9l4 4v13H6zM15 3.5v4h4M9 12h7M9 16h5"/>',
    cartella: '<path d="M3.5 6.5h6l2 2.500h9v9.500h-17z"/>',
    indietro: '<path d="M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3"/>',
    rifai: '<path d="M15 14l5-5-5-5M20 9H10a6 6 0 0 0 0 12h3"/>',
    cerca: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5"/>',
    sinistra: '<path d="M15 5l-7 7 7 7"/>',
    destra: '<path d="M9 5l7 7-7 7"/>',
    giu: '<path d="M6 9l6 6 6-6"/>',
    avanti: '<path d="M5 12h14M13 6l6 6-6 6"/>',
    piu: '<path d="M12 5v14M5 12h14"/>',
    meno: '<path d="M5 12h14"/>',
    chiudi: '<path d="M6 6l12 12M18 6L6 18"/>',
    spunta: '<path d="M5 12.5l4.5 4.5L19 7"/>',
    altro: '<g fill="currentColor" stroke="none"><circle cx="6" cy="12" r="1.4"/><circle cx="12" cy="12" r="1.4"/><circle cx="18" cy="12" r="1.4"/></g>',
    globo: '<circle cx="12" cy="12" r="8"/><path d="M4 12h16M12 4c2.5 2.5 2.5 13.5 0 16M12 4c-2.5 2.5-2.5 13.5 0 16"/>',
    lucchetto: '<rect x="5" y="11" width="14" height="9" rx="1"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    oggi: '<rect x="4" y="4" width="16" height="16" rx="1"/><path d="M8 9h8M8 13h8M8 17h5"/>',
    calendario: '<rect x="3.5" y="5" width="17" height="15" rx="1"/><path d="M3.5 10h17M8 3v4M16 3v4"/>',
    inbox: '<path d="M4 13l2.5-8h11L20 13v6H4z"/><path d="M4 13h5l1 2h4l1-2h5"/>',
    profilo: '<circle cx="12" cy="8.5" r="3.5"/><path d="M5 20c1.2-3.5 4-5 7-5s5.8 1.5 7 5"/>',
    filtro: '<path d="M4 6h16M7 12h10M10 18h4"/>',
    matita: '<path d="M4 20h4L19 9l-4-4L4 16z"/>',
    campana: '<path d="M6 16v-5a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 20.5a2 2 0 0 0 4 0"/>',
    cestino: '<path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
    camera: '<path d="M4 8h3l2-3h6l2 3h3v11H4z"/><circle cx="12" cy="13" r="3.5"/>',
    carica: '<path d="M12 16V4M7 9l5-5 5 5M5 20h14"/>',
    aggiorna: '<path d="M20 12a8 8 0 1 1-2.3-5.6M20 4v4h-4"/>',
    telefono: '<rect x="7" y="3" width="10" height="18" rx="2"/><path d="M11 18h2"/>',
    tablet: '<rect x="5" y="3" width="14" height="18" rx="2"/><path d="M11 18h2"/>',
    computer: '<rect x="5" y="5" width="14" height="10" rx="1"/><path d="M2.5 19h19"/>',
    orologio: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
    ingranaggio: '<circle cx="12" cy="12" r="3"/><path d="M10.300 3.500h3.400l.5 2.300 1.600.900 2.200-.700 1.700 2.900-1.700 1.600v1.900l1.700 1.600-1.700 2.900-2.200-.700-1.600.900-.5 2.300h-3.400l-.5-2.300-1.600-.900-2.200.700-1.700-2.900 1.700-1.600v-1.9L4.300 8.900 6 6l2.200.7 1.600-.9z"/>',
    persone: '<circle cx="9" cy="9" r="3.2"/><path d="M3 19.500c1-3.2 3.300-4.5 6-4.5s5 1.3 6 4.5M15.500 6.200a3 3 0 0 1 0 5.600M17.500 15.400c1.8.6 3 2 3.500 4.1"/>',
    archivio: '<rect x="3.5" y="4.5" width="17" height="4.5" rx="1"/><path d="M5 9v10.500h14V9M10 13h4"/>',
    comprimi: '<rect x="3.5" y="4.5" width="17" height="15" rx="1.5"/><path d="M9.5 4.500v15M16 9.500L13.500 12l2.500 2.500"/>',
    espandi: '<rect x="3.5" y="4.5" width="17" height="15" rx="1.5"/><path d="M9.5 4.500v15M13.500 9.500L16 12l-2.500 2.500"/>',
  };
  export type NomeIcona = keyof typeof ICONE;
</script>

<script lang="ts">
  let { nome, size = 22, spessore = 1.5 }: { nome: NomeIcona; size?: number; spessore?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={spessore} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <!-- Il contenuto è una costante del modulo, mai dati dell'utente. -->
  {@html ICONE[nome]}
</svg>
