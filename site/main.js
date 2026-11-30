/* Nerea — landing.
   Todo es progresivo: sin este archivo la página se lee entera, la ventana
   queda cerrada en su esquina y las instalaciones traen el AppImage puesto. */

(function () {
  "use strict";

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

  function resetBtn() {
    if (!activeBtn) return;
    activeBtn.classList.remove("is-playing");
    var label = activeBtn.querySelector("span");
    if (label && activeBtn.classList.contains("say-btn")) label.textContent = "Hear her";
    activeBtn = null;
  }

  function play(btn) {
    var src = new URL(btn.getAttribute("data-play"), window.location.href).href;

    if (activeBtn === btn && !player.paused) {
      player.pause();
      return;
    }

    resetBtn();
    activeBtn = btn;
    btn.classList.add("is-playing");
    var label = btn.querySelector("span");
    if (label && btn.classList.contains("say-btn")) label.textContent = "Playing";

    player.src = src;
    player.play().catch(function () {
      /* Autoplay bloqueado o archivo ausente: el botón vuelve a su estado. */
      resetBtn();
    });
  }

  player.addEventListener("ended", resetBtn);
  player.addEventListener("pause", function () {
    var label = activeBtn && activeBtn.querySelector("span");
    if (label && activeBtn.classList.contains("say-btn")) label.textContent = "Hear her";
  });

  players.forEach(function (btn) {
    btn.addEventListener("click", function () {
      play(btn);
    });
  });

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
