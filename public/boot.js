// Decides the desktop-pet boot surface before the React bundle is fetched.
// External file (not inline) so a strict Content-Security-Policy can forbid
// inline scripts. Must stay in sync with `shouldShowPetBootSurface` in
// src/features/widget/petBootSurface.ts: the pet window is 260x320 logical
// px, while `main` (min 960x640) and the fullscreen `overlay` are far
// larger. The query parameter is only present in browser previews
// (`?window=widget`).
(function () {
  try {
    var label = new URLSearchParams(window.location.search).get('window');
    var w = window.innerWidth;
    var h = window.innerHeight;
    var small = w > 0 && h > 0 && w <= 480 && h <= 480;
    if (label === 'widget' || (label === null && small)) {
      document.documentElement.classList.add('dex-widget-boot');
    }
  } catch (e) {
    /* boot styling must never break the app */
  }
})();
