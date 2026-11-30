# landing

Public site for the repository, published from `site/` with its own Pages
workflow. It does not touch the app: `cargo build` and `tauri build` are
unaffected. Branch `feat/landing`. The site is English; her spoken and written
lines stay in Spanish, which is the product itself.

## Specs

- **S1** Static page in `site/` (HTML, CSS, JS, no dependencies), published by
  `.github/workflows/pages.yml`. `ui/`, `crates/` and `src-tauri/` untouched.
- **S2** Only true material: the real sprites from `ui/avatar/`, the real voice
  lines from `assets/voice/bank/`, the real palette from `ui/style.css`, and
  facts from the README. No invented feature.
- **S3** **No real conversation.** Every chat line on the page is written for
  the page. The user's transcript is private and is not copied, paraphrased nor
  summarised here.
- **S4** The window mechanic is demonstrated, not described: a 176 × 256
  portrait that opens into the chat with her feet in place.
- **S5** Her expression changes with the section in view — the same device the
  app uses for state — behind a sticky rail, with the state named in mono.
- **S6** No console errors, no failed requests, no horizontal overflow at 320,
  390, 768, 1440. `prefers-reduced-motion` respected, keyboard reachable.
- **S7** Social card 1200×630 in `site/og.png`.
- **S8** The page breathes: dust drifting behind everything and a voice wave
  under the hero, both audio-reactive, with her sprite switching to `talking`
  while a line plays. Six voice lines with Japanese, Spanish and English, each
  with its own equaliser. Quiet with `prefers-reduced-motion`.

## Tasks

- T1 Assets: sprites to WebP, two voice lines to MP3, logo — done
- T2 Markup and styles — done
- T3 Behaviour: window, expressions, audio, copy — done
- T4 Social card, 404, workflow, README link — done

## Log

- **L1** «vamos con nerea y hagamos lo mejor de lo mejor comparado a todas estas
  que hemos hecho […] no uses mis chats reales jajaja ese quiero que sea
  privado, mi chat con ella»
- **L2** Direction: product = a companion who lives in a 176 × 256 corner;
  character = intimate, theatrical, a little possessive; world = a desk at
  night, her violet against the app's teal; moments = the portrait itself and
  the window opening; signature = the expression is the state.
- **L3** The user's captures were not used. The sprites are better than a GIF
  (crisp at any density, they cross-fade, and they are the app's own files), and
  the voice samples are already in the repository.
- **L4** «me encanta ahora solo falta dinamismo […] que en los dialogos sea en
  ingles para escuchar la voz y puedas escuchar mas de 1 audio de su voz […] la
  gente come mucho por los ojos». Seis líneas del banco con japonés, español e
  inglés; glosas en el chat; polvo y onda de voz con analizador de WebAudio. El
  chat demo se agrandó para que las glosas no se corten.
- **L5** «mi nav se estira apenas aparezco todo raro y los efectos de fondo […]
  no se ve […] el color pálido oscuro de la página es como raro, no contrasta
  con nerea». El nav tenía `backdrop-filter` sobre un fondo con `color-mix`:
  donde esa combinación falla, el nav queda sin fondo y se ve el contenido por
  detrás. Ahora es opaco, sin blur. La base pasa de un negro con tinte verde a
  negro neutro con superficies violeta, que es lo que hace resaltar su pelo y su
  vestido; el teal queda como única señal fría. El polvo pasa a halos con tres
  planos de profundidad y paralaje al hacer scroll, la onda tiene doble trazo,
  y hay viñeta y una luz violeta detrás de ella.
- **L6** «¿esos colores crees que contrasta con nerea?». Sí para la interfaz: el
  teal es complementario de su violeta. No para la atmósfera: el teal es el
  color de la app, no el de ella, y una onda teal lee como panel de control. Se
  compararon teal, violeta y ámbar sobre el mismo hero: el violeta se hunde en
  su paleta, el teal compite, el ámbar la hace resaltar más que ninguno. La luz
  de la habitación (polvo y onda) pasa a ámbar y el teal queda solo en botones,
  enlaces y rieles. El canvas lee el color de `--wave`.
- **L7** «esos botones celestes […] el simple nombre de nerea […] un título con
  un diseño genial […] los colorsitos que faltan». El botón pasa de teal a ámbar
  (la luz de la habitación manda; el teal queda solo dentro de la ventana de la
  app). El titular, el logotipo y los títulos de sección van en Instrument Serif
  —servida desde `site/assets/fonts`, 43 KB— con la segunda mitad en itálica. Los
  índices de sección toman el ámbar. Medido: ámbar sobre fondo 11.4:1, tinta
  oscura sobre ámbar 10:1.
