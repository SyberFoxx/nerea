# assistant — lo que separa a Nerea de un asistente de escritorio

Hoy es un chat con manos: contesta bien y toca la máquina, pero solo existe
cuando él le habla. Este archivo es el qué, en casillas que `mihari` cuenta en la
pestaña **Tasks** de este repositorio. El orden de ejecución sigue en
`work-queue.md`. Una tarea se cierra cuando su criterio se observó, no cuando
compiló.

## Tasks

### A · La capa de asistente

- [x] A1 — iniciativa: existe cuando él no le habla — un scheduler en el core y una herramienta `remind`; «recordame el turno a las 18» tiene que dispararse con el chat cerrado
- [ ] A2 — wake word: llamarla por nombre — hoy es SUPER+X; falta detección sobre audio continuo (VAD + keyword spotting) y un estado de escucha que no grabe todo
- [ ] A3 — presencia: overlay flotante en vez de una ventana que abre y cierra — no roba foco, aparece cuando hace falta
- [ ] A4 — voz hablada: prender el TTS — el motor existe y `speak = false`; falta el reinicio fuera del cooldown de 3 minutos y cortar cuando él empieza a hablar
- [x] A5 — regla de acción-primero en el prompt — «si te piden una acción, primero la herramienta, después el texto»: dos líneas que arreglan la prosa que reemplaza la acción

### M · Mihari: los dos se miran

- [x] M1 — `mihari` en la allowlist de Nerea — hoy no está; `mihari --once`, `mihari --json` y `mihari --json --full` como fingerprints confiados, así responde «¿cómo está el repo X?» sin gastar cuatro `git`
- [x] M2 — herramienta `repos` en vez de `run_command` — lee `mihari --json --full`, lo formatea compacto y le ahorra al modelo parsear decenas de KB de JSON dentro del contexto
- [ ] M3 — formato de tareas compartido — este archivo es el contrato: mihari lee `odd/tasks/*.md` y sus casillas; lo que Nerea escriba fuera de ese formato, mihari no lo ve
- [ ] M4 — Nerea propone tareas — «anotá que falta X» crea una casilla en `odd/tasks/` con la tarjeta de aprobación; el camino de escritura ya existe
- [ ] M5 — Mihari pregunta a Nerea — una tecla en mihari que consulte a Nerea por el repositorio seleccionado, en vez de escribirle el nombre a mano en el chat

### E · Capacidades que hoy no existen

- [ ] E1 — `look`: visión real — mandar una captura al modelo. Hoy solo hay OCR de texto (`grim` + `tesseract`): no puede ver un error, un gráfico ni un juego. Es la diferencia entre «leé lo que dice la pantalla» y «mirá qué está mal»
- [x] E2 — `fetch`: leer una URL como texto — hoy no existe. `docs` es solo context7 (documentación de librerías) y `xdg-open` abre pero no lee. `reqwest` ya está en el árbol
- [ ] E3 — `web`: búsqueda web general — hoy no hay ninguna. Sin esto no puede responder «qué pasó con X» ni «cuánto sale Y» con datos frescos
- [x] E4 — `clipboard`: leer y escribir el portapapeles como herramienta tipada — hoy es `run_command` con `wl-paste`, o sea una tarjeta de aprobación para pegar algo que él ya copió
- [x] E5 — `notify`: avisar sin abrir el chat — el hermano chico de A1: A1 decide *cuándo*, esto resuelve *cómo*
- [x] E6 — `window`: enfocar, mover y cambiar de escritorio con argumentos tipados — de paso reemplaza y sella D2, que hoy es la única salida

### F · Convivencia: lo que hace que se pueda vivir con ella

- [x] F1 — ajustes en la app — prender voz, revocar un «Siempre», ver el gasto del turno. Hoy revocar un comando confiado es editar `tools.toml` a mano: `remember_command` existe y `forget` no
- [ ] F2 — deshacer — `apply_change` guarda backup antes de escribir, pero no hay un «deshacé eso»
- [ ] F3 — adjuntar al chat — arrastrar un archivo o elegirlo, en vez de escribir la ruta a mano
- [ ] F4 — arranque automático y bandeja — que esté sin que él la abra, y que cerrar la ventana no mate el proceso
- [x] F5 — no molestar — horarios y ventanas silenciosas. Sin esto, A1 se vuelve un problema en una semana
- [ ] F6 — ver el gasto — tokens y costo por turno. Hoy no hay ni una línea

### G · Robustez

- [ ] G1 — modelo local de respaldo — sin internet hoy es muda. Un modelo chico local para no cortar el hilo, o al menos para decir «estoy sin red»
- [ ] G2 — briefing de la mañana — el primer caso de uso real de A1: mihari, los sensores y la agenda en un párrafo, a la hora que él diga
- [ ] G3 — vigilar errores — un watcher de unidades fallidas y `journalctl` que avise solo. Ya encontró dos mounts rotos a pedido; esto los reporta sin que se lo pidan

### U · Utilidad concreta

- [ ] U1 — Spotify por tema — Web API: Client Credentials para buscar y OAuth `user-modify-playback-state` para sonar; requiere que él registre la app en developer.spotify.com
- [x] U2 — Spotify barato — `spotify:search:<query>`: no elige el tema, deja la búsqueda servida y elige él; una hora de trabajo
- [ ] U3 — agenda y correo — hoy no hay nada; CalDAV + IMAP locales, lectura primero y escritura después
- [ ] U4 — WhatsApp — el puente no oficial viola los términos y el riesgo es que le bloqueen el número; la alternativa segura es `xdg-open https://wa.me/<numero>`. Decisión suya, no técnica

### D · La deuda que ya duele

- [ ] D1 — papelera real — hoy borra de verdad solo dentro de las raíces permitidas; fuera de eso no hay trash
- [x] D2 — `hyprctl dispatch exec <cualquier cosa>` — bypass conocido de la allowlist, todavía sin sellar; se cierra cuando exista E6
- [x] D3 — actualización propia — hay release y la app instalada no se entera
- [x] D4 — CI corre la suite — compila artefactos y no corre los tests: un release roto puede salir verde
- [ ] D5 — recall semántico — hoy es léxico; una paráfrasis no encuentra el turno viejo
- [ ] D6 — el CLI no tiene herramientas — no hay forma headless de probar las que tiene la app
- [ ] D7 — sanitizador de DSML — si alguna vez se restringen las herramientas, el modelo escribe su sintaxis en la prosa
- [ ] D8 — arranca el turno en inglés — cosmético, pero rompe la voz

## Orden sugerido

1. **A5**, **M1** y **E4**: horas, sin dependencias, y ya se notan. `clipboard` saca una tarjeta de aprobación de algo que él ya copió.
2. **E1** y **E2**: visión y URL leída. Son las dos que más veces van a sonar en la práctica, y ninguna es grande.
3. **A1**: es lo que la convierte en asistente. Sin iniciativa, todo lo demás es un chat más cómodo. **G2** es su primer caso de uso, y **E5**/**F5** son parte del mismo paquete.
4. **M2** y **M3**: baratos, y hacen que los dos proyectos se alimenten.
5. **E6**: reemplaza el único bypass que queda y de paso le da ventanas.
6. **A2** después de A1: el nombre sin iniciativa solo sirve para preguntar cosas.
7. **A3**/**A4** cuando A1 ya avise sola.
8. **F1**/**F2**: sin revocar ni deshacer, cada permiso nuevo es una deuda que se paga a mano.
9. **U1** cuando él decida registrar la app. **U4** no se toca sin su decisión.
10. **E3**, **G1**, **G3** y **F3**/**F4**/**F6** cuando el resto ya esté firme.
