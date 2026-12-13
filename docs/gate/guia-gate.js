/* ===== Puerta de contraseña de las guías (compartida con todo helionacon-ui.github.io) =====
   Se añade al final del asig-nav.js común de cada guía (va en todas las páginas).
   Valida contra el mismo gate.json de JeraMath (ruta absoluta, mismo dominio) y guarda el
   desbloqueo en localStorage por dominio, así que entrar una vez vale para todas las guías
   y para JeraMath. La contraseña cambia cada 30 días; al cambiar, vuelve a pedirla. */
(function () {
  try {
    var KEY = "helionacon_gate";
    var GATE_URL = "/jeralab/gate.json";

    var ov = document.createElement("div");
    ov.id = "hgate";
    ov.setAttribute("style",
      "position:fixed;inset:0;z-index:2147483647;display:flex;flex-direction:column;" +
      "align-items:center;justify-content:center;gap:14px;background:#0c2340;color:#cfe0f2;" +
      "font-family:system-ui,-apple-system,sans-serif;text-align:center;padding:24px");
    ov.innerHTML =
      '<div style="font-size:3rem;font-weight:700;color:#2f6fb0;line-height:1">ᛃ</div>' +
      '<div style="font-size:1.1rem;letter-spacing:.08em">Apuntes</div>' +
      '<div style="font-size:.9rem;opacity:.8">Introduce la contraseña para entrar</div>' +
      '<form id="hgate-form" style="display:flex;flex-direction:column;gap:10px;width:min(320px,90vw)">' +
      '<input id="hgate-input" type="password" autocomplete="off" autocapitalize="off" autocorrect="off" ' +
      'spellcheck="false" placeholder="Contraseña" style="font-size:1.1rem;padding:10px 12px;' +
      'border-radius:8px;border:1px solid #2f6fb0;background:#0a1b31;color:#eaf2fb;text-align:center;letter-spacing:.15em">' +
      '<button id="hgate-btn" type="submit" style="font-size:1rem;padding:10px 12px;border-radius:8px;' +
      'border:none;background:#2f6fb0;color:#fff;cursor:pointer">Entrar</button></form>' +
      '<div id="hgate-msg" style="min-height:1.2em;font-size:.85rem;color:#ff9a9a"></div>';

    var cfg = null;

    function show() {
      if (!document.body) { document.addEventListener("DOMContentLoaded", show); return; }
      if (document.getElementById("hgate")) return;
      document.body.appendChild(ov);
      wire();
    }
    function hide() { if (ov && ov.parentNode) ov.parentNode.removeChild(ov); }

    function hexToBytes(h) { var a = new Uint8Array(h.length / 2); for (var i = 0; i < a.length; i++) a[i] = parseInt(h.substr(i * 2, 2), 16); return a; }
    function bytesToHex(b) { return Array.prototype.map.call(new Uint8Array(b), function (x) { return x.toString(16).padStart(2, "0"); }).join(""); }
    async function pbkdf2Hex(pw, saltHex, iter) {
      var enc = new TextEncoder();
      var key = await crypto.subtle.importKey("raw", enc.encode(pw), "PBKDF2", false, ["deriveBits"]);
      var bits = await crypto.subtle.deriveBits({ name: "PBKDF2", salt: hexToBytes(saltHex), iterations: iter, hash: "SHA-256" }, key, 256);
      return bytesToHex(bits);
    }

    function wire() {
      var form = document.getElementById("hgate-form");
      var input = document.getElementById("hgate-input");
      var btn = document.getElementById("hgate-btn");
      var msg = document.getElementById("hgate-msg");
      setTimeout(function () { if (input) input.focus(); }, 100);
      form.addEventListener("submit", async function (e) {
        e.preventDefault(); msg.textContent = "";
        var pw = input.value.toLowerCase().replace(/[^a-z0-9]/g, "");
        if (!pw) return;
        if (!cfg) { msg.textContent = "No se pudo cargar la verificación. Reintenta."; return; }
        btn.disabled = true; btn.textContent = "Comprobando…";
        try {
          var h = await pbkdf2Hex(pw, cfg.salt, cfg.iterations);
          if (cfg.hashes && cfg.hashes.indexOf(h) >= 0) { localStorage.setItem(KEY, String(cfg.period)); hide(); }
          else { msg.textContent = "Contraseña incorrecta."; input.select(); }
        } catch (_) { msg.textContent = "Error al comprobar la contraseña."; }
        finally { btn.disabled = false; btn.textContent = "Entrar"; }
      });
    }

    show();
    fetch(GATE_URL, { cache: "no-store" })
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (j) { cfg = j; if (cfg && localStorage.getItem(KEY) === String(cfg.period)) hide(); })
      .catch(function () { });
  } catch (e) { /* ante cualquier fallo, no bloquear la guía */ }
})();
