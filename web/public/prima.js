// Gira prima di tutto il resto: mette subito i colori del tema scelto su questo dispositivo,
// così ricaricando la pagina non si vede un lampo del colore sbagliato (bianco, o chiaro con il tema scuro).
(function () {
  try {
    var root = document.documentElement;
    var pref = { modo: 'sistema', tema: 'carta' };
    try { var p = JSON.parse(localStorage.getItem('th-theme-prefs') || 'null'); if (p) { pref.modo = p.modo || pref.modo; pref.tema = p.tema || pref.tema; } } catch (e) {}
    var scuro = pref.modo === 'scuro' || (pref.modo === 'sistema' && matchMedia('(prefers-color-scheme: dark)').matches);
    if (pref.modo === 'orari') {
      var o = JSON.parse(localStorage.getItem('th-theme-orari') || 'null') || {};
      var m = function (h, base) { return /^([01]\d|2[0-3]):[0-5]\d$/.test(h) ? +h.slice(0, 2) * 60 + +h.slice(3, 5) : base; };
      var da = m(o.scuroDa, 1200), fino = m(o.scuroFino, 420), d = new Date(), ora = d.getHours() * 60 + d.getMinutes();
      scuro = da === fino ? false : da < fino ? ora >= da && ora < fino : ora >= da || ora < fino;
    }
    var tipo = scuro ? 'scuro' : 'chiaro';
    var temi = JSON.parse(localStorage.getItem('th-theme-cache') || '[]');
    var tema = temi.filter(function (t) { return t.id === pref.tema; })[0] || temi.filter(function (t) { return t.id === 'carta'; })[0] || temi[0];
    root.dataset.tipo = tipo;
    root.style.colorScheme = scuro ? 'dark' : 'light';
    var c = tema && tema[tipo];
    if (!c) return;
    var mappa = { '--sfondo': c.sfondo, '--superficie': c.superficie, '--inchiostro': c.inchiostro, '--inchiostro-2': c.inchiostro2, '--attenuato': c.attenuato, '--filetto': c.filetto, '--accento': c.accento, '--su-accento': c.suAccento };
    for (var k in mappa) if (/^#[0-9a-fA-F]{6}$/.test(mappa[k])) root.style.setProperty(k, mappa[k]);
    root.dataset.tema = tema.id;
    var meta = document.querySelector('meta[name="theme-color"]');
    if (meta && /^#[0-9a-fA-F]{6}$/.test(c.sfondo)) meta.setAttribute('content', c.sfondo);
  } catch (e) {}
})();
