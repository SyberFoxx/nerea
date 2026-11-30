/* Nerea — landing.
   Todo es progresivo: sin este archivo la página se lee entera, la ventana
   queda cerrada en su esquina y las instalaciones traen el AppImage puesto. */

(function () {
  "use strict";

  var root = document.documentElement;

  var reduce =
    window.matchMedia &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  /* ── la ventana ────────────────────────────────────────────────
     Abre y cierra el panel. La ventana crece desde su esquina: el contenido
     está anclado a la derecha y no se reacomoda. */

  var stage = document.querySelector(".stage");
  var win = stage && stage.querySelector(".win");

  if (stage && win) {
    var setOpen = function (open) {
      win.setAttribute("aria-pressed", open ? "true" : "false");
      stage.setAttribute("data-open", open ? "true" : "false");
    };

    win.addEventListener("click", function () {
      setOpen(win.getAttribute("aria-pressed") !== "true");
    });

    win.addEventListener("keydown", function (event) {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        setOpen(win.getAttribute("aria-pressed") !== "true");
      }
    });

    /* Al tocar fuera se cierra, como el panel real. */
    document.addEventListener("click", function (event) {
      if (!stage.contains(event.target) && win.getAttribute("aria-pressed") === "true") {
        setOpen(false);
      }
    });
  }

  /* ── la expresión sigue a la sección ───────────────────────────
     El mismo mecanismo de la app: una lista de estados y un fotograma por
     estado. Acá el estado lo decide lo que estás leyendo. */

  var sections = Array.prototype.slice.call(document.querySelectorAll("[data-face]"));
  var faces = Array.prototype.slice.call(document.querySelectorAll(".rail-img"));
  var faceName = document.querySelector("[data-state-name]");
  var current = null;

  function paint(face) {
    if (face === current) return;
    current = face;

    faces.forEach(function (img) {
      var on = img.getAttribute("data-state") === face;
      if (on && !img.getAttribute("src")) img.setAttribute("src", img.getAttribute("data-src"));
      img.classList.toggle("is-on", on);
    });

    if (faceName) faceName.textContent = face;
  }

  function update() {
    if (!sections.length) return;
    var line = window.innerHeight * 0.4;
    var pick = sections[0];
    for (var i = 0; i < sections.length; i++) {
      if (sections[i].getBoundingClientRect().top <= line) pick = sections[i];
    }
    paint(pick.getAttribute("data-face"));
  }

  if (sections.length && faces.length) {
    paint(sections[0].getAttribute("data-face"));

    var pending = false;
    window.addEventListener(
      "scroll",
      function () {
        if (pending) return;
        pending = true;
        window.requestAnimationFrame(function () {
          pending = false;
          update();
        });
      },
      { passive: true },
    );
    window.addEventListener("resize", update);
    update();
  }

  /* Las expresiones que todavía no se usaron se descargan después del primer
     pintado: pesan, y no hacen falta para leer. */
  window.addEventListener("load", function () {
    window.setTimeout(function () {
      faces.forEach(function (img) {
        if (img.getAttribute("src")) return;
        var src = img.getAttribute("data-src");
        if (!src) return;
        var pre = new Image();
        pre.src = src;
      });
    }, 1200);
  });

  /* ── su voz ────────────────────────────────────────────────────
     Un solo reproductor para todos los botones: dos líneas sonando a la vez
     suena a error, no a demo. */

  var player = new Audio();
  var players = Array.prototype.slice.call(document.querySelectorAll("[data-play]"));
  var activeBtn = null;
  var heroBtn = document.querySelector(".say-btn");
  var heroSprite = document.querySelector(".sprite");
  var HERO_FACE = "assets/avatar/idle.webp";
  var SPEAK_FACE = "assets/avatar/talking.webp";

  /* El análisis de la voz: una sola cadena para todo. Los graves mueven el
     polvo, el ecualizador y el aura. */
  var audio = { ctx: null, analyser: null, bins: null, level: 0 };

  function ensureAudio() {
    if (audio.ctx) return;
    var Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    try {
      audio.ctx = new Ctx();
      audio.analyser = audio.ctx.createAnalyser();
      audio.analyser.fftSize = 256;
      audio.analyser.smoothingTimeConstant = 0.72;
      audio.bins = new Uint8Array(audio.analyser.frequencyBinCount);
      var src = audio.ctx.createMediaElementSource(player);
      src.connect(audio.analyser);
      audio.analyser.connect(audio.ctx.destination);
    } catch (e) {
      audio.ctx = null;
    }
  }

  function resetBtn(btn) {
    if (!btn) return;
    btn.classList.remove("is-playing");
    var label = btn.querySelector(".lbl");
    if (label) label.textContent = "Hear her";
    if (btn === heroBtn && heroSprite) heroSprite.setAttribute("src", HERO_FACE);
  }

  function play(btn) {
    var src = new URL(btn.getAttribute("data-play"), window.location.href).href;

    if (activeBtn === btn && !player.paused) {
      player.pause();
      return;
    }

    resetBtn(activeBtn);
    ensureAudio();
    if (audio.ctx && audio.ctx.state === "suspended") audio.ctx.resume();

    activeBtn = btn;
    btn.classList.add("is-playing");
    var label = btn.querySelector(".lbl");
    if (label) label.textContent = "Playing";
    if (btn === heroBtn && heroSprite) heroSprite.setAttribute("src", SPEAK_FACE);

    player.src = src;
    player.play().catch(function () {
      resetBtn(activeBtn);
      activeBtn = null;
    });
  }

  player.addEventListener("ended", function () {
    resetBtn(activeBtn);
    activeBtn = null;
  });

  player.addEventListener("pause", function () {
    if (player.ended) return;
    var label = activeBtn && activeBtn.querySelector(".lbl");
    if (label) label.textContent = "Hear her";
    if (activeBtn === heroBtn && heroSprite) heroSprite.setAttribute("src", HERO_FACE);
  });

  players.forEach(function (btn) {
    btn.addEventListener("click", function () {
      play(btn);
    });
  });

  /* ── la sala ───────────────────────────────────────────────────
     Polvo en el aire, a la deriva, y un aura que sale de ella. Las dos cosas
     suben con el nivel de la voz: cuando habla, la página se ilumina. */

  (function room() {
    var canvas = document.getElementById("room");
    if (!canvas || !canvas.getContext) return;

    var ctx = canvas.getContext("2d");
    if (!ctx) return;

    var wave = document.getElementById("wave");
    var wctx = wave && wave.getContext ? wave.getContext("2d") : null;

    /* El color de la atmósfera sale del CSS: así la onda y el polvo pueden ser
       de ella sin tocar el código. */
    var WAVE = "46,196,182";
    var PALE = "236,235,240";

    var dpr = 1;
    var W = 0;
    var H = 0;
    var motes = [];
    var sprites = null;
    var t = 0;
    var last = 0;
    var lastScroll = 0;

    /* Un halo pre-renderizado por color: dibujar un degradado radial por mota
       sería cientos de degradados por frame. */
    function glow(rgb) {
      var c = document.createElement("canvas");
      c.width = c.height = 64;
      var g = c.getContext("2d");
      var grd = g.createRadialGradient(32, 32, 0, 32, 32, 32);
      grd.addColorStop(0, "rgba(" + rgb + ",0.95)");
      grd.addColorStop(0.32, "rgba(" + rgb + ",0.42)");
      grd.addColorStop(1, "rgba(" + rgb + ",0)");
      g.fillStyle = grd;
      g.fillRect(0, 0, 64, 64);
      return c;
    }

    function readWave() {
      var v = getComputedStyle(root).getPropertyValue("--wave").trim();
      if (v.charAt(0) !== "#") return;
      if (v.length === 4) v = "#" + v[1] + v[1] + v[2] + v[2] + v[3] + v[3];
      WAVE =
        parseInt(v.slice(1, 3), 16) +
        "," +
        parseInt(v.slice(3, 5), 16) +
        "," +
        parseInt(v.slice(5, 7), 16);
    }

    function seed(m) {
      m.x = Math.random() * W;
      m.y = Math.random() * H;
      var d = Math.random();
      m.depth = d < 0.62 ? 0.3 : d < 0.88 ? 0.62 : 1;
      m.size =
        (m.depth === 1 ? 18 : m.depth === 0.62 ? 12 : 8) + Math.random() * 8;
      m.vy = (6 + Math.random() * 10) * m.depth;
      m.ph = Math.random() * 6.2832;
      m.a = (0.1 + Math.random() * 0.14) * m.depth;
      m.teal = Math.random() < 0.52;
      return m;
    }

    function resize() {
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      W = window.innerWidth;
      H = window.innerHeight;
      canvas.width = Math.round(W * dpr);
      canvas.height = Math.round(H * dpr);
      canvas.style.width = W + "px";
      canvas.style.height = H + "px";
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

      readWave();
      sprites = { wave: glow(WAVE), pale: glow(PALE) };

      var want = Math.round(((W * H) / 1e6) * 70);
      while (motes.length > want) motes.pop();
      while (motes.length < want) motes.push(seed({}));

      if (wctx && wave) {
        wave.width = Math.round(wave.clientWidth * dpr);
        wave.height = Math.round(wave.clientHeight * dpr);
        wctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      }

      if (reduce) draw(0);
    }

    function level() {
      if (!audio.analyser) {
        audio.level *= 0.94;
        return audio.level;
      }
      audio.analyser.getByteFrequencyData(audio.bins);
      var sum = 0;
      for (var i = 0; i < audio.bins.length; i++) sum += audio.bins[i];
      var now = sum / audio.bins.length / 255;
      audio.level += (now - audio.level) * 0.18;
      return audio.level;
    }

    function draw(dt) {
      var lvl = level();
      var boost = 1 + lvl * 2.6;

      ctx.clearRect(0, 0, W, H);

      var sy = window.pageYOffset || document.documentElement.scrollTop || 0;
      var dsy = sy - lastScroll;
      lastScroll = sy;

      for (var i = 0; i < motes.length; i++) {
        var m = motes[i];
        m.y -= (m.vy * dt) / 1000;
        m.y -= dsy * m.depth * 0.22;
        m.x += Math.sin(t * 0.6 + m.ph) * 0.35;

        if (m.y < -40) m.y += H + 80;
        else if (m.y > H + 40) m.y -= H + 80;
        if (m.x < -40) m.x = W + 40;
        else if (m.x > W + 40) m.x = -40;

        var size = m.size * (1 + lvl * 0.4);
        ctx.globalAlpha = Math.min(1, m.a * boost);
        ctx.drawImage(
          m.teal ? sprites.wave : sprites.pale,
          m.x - size / 2,
          m.y - size / 2,
          size,
          size,
        );
      }
      ctx.globalAlpha = 1;

      /* Ecualizador del botón que está sonando. */
      if (activeBtn) {
        var bars = activeBtn.querySelectorAll(".eq i");
        for (var b = 0; b < bars.length; b++) {
          var v = audio.bins
            ? (audio.bins[Math.min(audio.bins.length - 1, 2 + b * 3)] || 0) / 255
            : lvl;
          var val = Math.max(0.14, Math.min(1, v * (1 + b * 0.32)));
          bars[b].style.transform = "scaleY(" + val.toFixed(3) + ")";
        }
      }

      /* La onda: respira sola y se abre con la voz. Doble trazo para que tenga
         cuerpo: uno ancho y tenue, otro fino y brillante. */
      if (wctx && wave && wave.clientWidth) {
        var ww = wave.clientWidth;
        var wh = wave.clientHeight;
        wctx.clearRect(0, 0, ww, wh);
        var mid = wh * 0.5;
        var amp = 20 + lvl * 74;
        var step = 4;

        function yAt(x) {
          var env = Math.pow(Math.sin((x / ww) * Math.PI), 0.5);
          var v =
            Math.sin(x * 0.0042 + t * 1.15) * 0.42 +
            Math.sin(x * 0.0115 - t * 0.72) * 0.24 +
            Math.sin(x * 0.0018 + t * 0.38) * 0.34;
          return mid + v * env * amp;
        }

        wctx.beginPath();
        wctx.moveTo(0, yAt(0));
        for (var x = step; x <= ww; x += step) wctx.lineTo(x, yAt(x));
        for (var x2 = ww; x2 >= 0; x2 -= step)
          wctx.lineTo(x2, mid - (yAt(x2) - mid));
        wctx.closePath();
        wctx.fillStyle = "rgba(" + WAVE + ",0.08)";
        wctx.fill();

        wctx.beginPath();
        wctx.moveTo(0, yAt(0));
        for (var x3 = step; x3 <= ww; x3 += step) wctx.lineTo(x3, yAt(x3));
        wctx.lineJoin = "round";
        wctx.strokeStyle = "rgba(" + WAVE + ",0.14)";
        wctx.lineWidth = 7;
        wctx.stroke();
        wctx.strokeStyle = "rgba(" + WAVE + ",0.62)";
        wctx.lineWidth = 1.4;
        wctx.stroke();
      }
    }

    function frame(now) {
      if (!last) last = now;
      var dt = Math.min(now - last, 60);
      last = now;
      t += dt / 1000;
      draw(dt);
      window.requestAnimationFrame(frame);
    }

    resize();
    window.addEventListener("resize", resize);

    if (reduce) draw(0);
    else window.requestAnimationFrame(frame);

    document.addEventListener("visibilitychange", function () {
      last = 0;
    });
  })();

  /* ── instalación ───────────────────────────────────────────────
     Cada pestaña escribe el comando real del README. Sin JS queda AppImage. */

  var PKG = {
    appimage: {
      cmd: "chmod +x Nerea_*_amd64.AppImage\n./Nerea_*_amd64.AppImage",
      note: "Take the AppImage from Releases. It is self-contained: nothing else to install.",
    },
    deb: {
      cmd: "sudo apt install ./nerea_*_amd64.deb",
      note: "Download the .deb from Releases, then run this where it landed.",
    },
    source: {
      cmd:
        "# Arch / CachyOS\n" +
        "sudo pacman -S webkit2gtk-4.1 gtk3 libsoup3 base-devel\n\n" +
        "git clone https://github.com/SyberFoxx/nerea && cd nerea\n" +
        "cargo run -p nerea-desktop",
      note: "Keys never touch a file: `cargo run -p nerea-cli -- key set opencode-go`.",
    },
  };

  var chips = Array.prototype.slice.call(document.querySelectorAll("[data-pkg]"));
  var cmdEl = document.querySelector("[data-cmd]");
  var noteEl = document.querySelector("[data-note]");
  var copyBtn = document.querySelector("[data-copy]");

  function selectPkg(id) {
    var item = PKG[id];
    if (!item) return;
    chips.forEach(function (chip) {
      chip.setAttribute(
        "aria-pressed",
        chip.getAttribute("data-pkg") === id ? "true" : "false",
      );
    });
    if (cmdEl) cmdEl.textContent = item.cmd;
    if (noteEl) noteEl.textContent = item.note;
    if (copyBtn) {
      var label = copyBtn.querySelector("span");
      if (label) label.textContent = "Copy";
      copyBtn.classList.remove("copied");
    }
  }

  chips.forEach(function (chip, index) {
    chip.addEventListener("click", function () {
      selectPkg(chip.getAttribute("data-pkg"));
    });
    chip.addEventListener("keydown", function (event) {
      var step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
      if (!step) return;
      event.preventDefault();
      var next = chips[(index + step + chips.length) % chips.length];
      next.focus();
      selectPkg(next.getAttribute("data-pkg"));
    });
  });

  /* ── copiar ────────────────────────────────────────────────── */

  if (copyBtn && cmdEl) {
    copyBtn.addEventListener("click", function () {
      var text = cmdEl.textContent || "";

      function done() {
        var label = copyBtn.querySelector("span");
        if (label) label.textContent = "Copied";
        copyBtn.classList.add("copied");
        window.setTimeout(function () {
          if (label) label.textContent = "Copy";
          copyBtn.classList.remove("copied");
        }, 1600);
      }

      function fallback() {
        var area = document.createElement("textarea");
        area.value = text;
        area.setAttribute("readonly", "");
        area.style.position = "fixed";
        area.style.opacity = "0";
        document.body.appendChild(area);
        area.select();
        try {
          document.execCommand("copy");
          done();
        } catch (e) {
          /* Sin portapapeles: el comando sigue visible. */
        }
        area.remove();
      }

      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(done, fallback);
      } else {
        fallback();
      }
    });
  }
})();
