# no-tengo-enie

*In English:* a small Wayland input method for niri (and in principle other compositors with
`zwp_input_method_v2`): hold a letter down and a popup offers its accented variants, `n` → `ñ`,
`e` → `é è ê ë €`, `?` → `¿`. Useful on a US keyboard when you write Spanish (or French,
German, Portuguese…). The rest of this README is in Spanish; the code comments are in English.

El nombre viene de "no tengo eñe": mi teclado no tiene la tecla `ñ`.

Un programa chico para [niri](https://github.com/YaLTeR/niri) y otros compositores Wayland
con `zwp_input_method_v2`: mantienes presionada una letra y aparece un popup con sus variantes
con acento. Es el "mantener presionado" de los celulares, de macOS y de KDE Plasma, para quien
escribe en español con un teclado estadounidense y no quiere cambiar de distribución ni
aprenderse la tecla Compose.

> **Hecho con IA.** El programa lo diseñó y lo escribió Claude Code (Claude, de Anthropic) a
> partir de lo que le pedí, y lo uso en mi propio escritorio con niri. La traducción al
> inglés de los comentarios, este README y las capturas también los hizo Claude. Lo que se
> probó está en [Qué se probó](#qué-se-probó). Lee el código antes de confiarle tu teclado: son
> unas 580 líneas en un solo archivo, `src/main.rs`.

![Mantener ?, n y e: el popup y lo que queda escrito](img/demo.gif)

El ejecutable se llama `no-tengo-enie`. (Antes se llamaba accent-hold.)

## Cómo se usa

Con el programa corriendo, en cualquier campo de texto:

- **Presionar y soltar rápido** escribe la letra normal, como siempre.
- **Mantenerla presionada** más de 400 ms abre el popup, junto al cursor de texto.
- Con **Shift** salen las mayúsculas: `Shift` + `n` mantenida ofrece `Ñ`.

![Mantener la n: el popup ofrece ñ](img/enie.png)

| Letra | Variantes, en el orden del popup |
|---|---|
| `a` | á à â ä ã å æ ª |
| `e` | é è ê ë € |
| `i` | í ì î ï |
| `o` | ó ò ô ö õ ø œ º |
| `u` | ú ü ù û |
| `n` | ñ |
| `c` | ç |
| `s` | ß § |
| `y` | ý ÿ |
| `?` | ¿ |
| `!` | ¡ |

Las mayúsculas se sacan solas de esta tabla. Las variantes que no tienen una mayúscula de un
solo carácter (`ß`, `€`, `ª`, `º`, `§`) se quedan como están.

Con el popup abierto:

| Tecla | Qué hace |
|---|---|
| `1` … `9` | escribe esa variante |
| `←` `→`, `↑` `↓`, `Tab` `Shift+Tab` | mueven la selección (da la vuelta al llegar al final) |
| `Enter` | escribe la variante seleccionada |
| `Esc` | escribe la letra normal; el `Esc` no le llega a la aplicación |
| `Backspace` o `Supr` | cierra el popup sin escribir nada |
| cualquier otra tecla | escribe la letra normal y después esa tecla |

![Las variantes de la e, con la tercera seleccionada](img/variants.png)

Detalles que conviene saber:

- La letra aparece al **soltarla**, no al presionarla. No hay otra forma: hasta que la sueltas
  no se sabe si la vas a mantener. macOS y KDE hacen lo mismo.
- **Escribir rápido no desordena nada.** Si presionas otra tecla mientras una letra con
  variantes sigue abajo, primero se escribe esa letra y después la otra. Lo mismo si cambian
  los modificadores.
- Con **Ctrl, Alt o Super** presionados no se retiene ninguna letra, así que los atajos
  (`Ctrl+a`, `Ctrl+e`…) funcionan igual que siempre.
- Los números son las teclas de la **fila de arriba**, por su posición física, sea cual sea la
  distribución. Los del teclado numérico cuentan como "cualquier otra tecla", y también un
  número que no tiene variante (`9` en el popup de la `a`, que tiene ocho).
- `Shift`, `Ctrl` y las demás teclas modificadoras no cierran el popup.

## Instalación

Hace falta Rust 1.85 o más nuevo, `pkg-config` y las cabeceras de libxkbcommon, cairo y pango
(son las listas que usa el instalador de mis dotfiles):

| Distribución | Paquetes |
|---|---|
| Fedora | `gcc pkgconf-pkg-config wayland-devel libxkbcommon-devel cairo-devel cairo-gobject-devel pango-devel glib2-devel` |
| Debian, Ubuntu | `build-essential pkg-config libwayland-dev libxkbcommon-dev libcairo2-dev libpango1.0-dev libglib2.0-dev` |
| Arch | `base-devel pkgconf wayland libxkbcommon cairo pango` |

```sh
git clone https://github.com/sl33pii/no-tengo-enie.git
cd no-tengo-enie
cargo build --release --locked
install -m755 target/release/no-tengo-enie ~/.local/bin/
```

Para probarlo, lánzalo desde una terminal de tu sesión de niri y mantén una letra en
cualquier campo de texto:

```sh
no-tengo-enie
```

Para pararlo, `Ctrl+C` en esa terminal, o `pkill -x no-tengo-enie`. Al salir, el teclado
vuelve a la normalidad en el acto: el compositor suelta la captura del teclado.

## Arranque automático con niri

En `~/.config/niri/config.kdl`:

```kdl
spawn-at-startup "no-tengo-enie"
```

Si `~/.local/bin` no está en el `PATH` con el que arranca niri, pon la ruta completa. Para
guardar lo que escribe en un log:

```kdl
spawn-sh-at-startup "no-tengo-enie >~/.cache/no-tengo-enie.log 2>&1"
```

## Configuración

Una sola opción en la línea de comandos:

| Opción | Por defecto | Qué es |
|---|---|---|
| `--delay MS`, `-d MS` | `400` | milisegundos que hay que mantener la letra para que salga el popup |

Un valor que no es un número se ignora y se usa 400. `--help` muestra el uso.

Todo lo demás está compilado, al principio de `src/main.rs`, en la sección `Configuration`:

- **`TABLE`**: las letras y sus variantes. El orden es el del popup (y el número que se
  presiona). Por ejemplo, para guiones largos o la `ł` polaca:

  ```rust
  ('-', &["–", "—"]),
  ('l', &["ł"]),
  ```

- **`C_*`**: los colores (gruvbox), y **`FONT_CHAR`** / **`FONT_HINT`**: las fuentes.
- El tamaño de las celdas está en `render()` (`cell_w, cell_h, pad, gap`).

Después de cambiar algo, compila e instala otra vez y reinicia el programa.

## Cómo funciona

```
 teclado ─▶ niri ─(primero los atajos de niri)─▶ no-tengo-enie ─▶ teclado virtual ─▶ aplicación
                                                      │
                                                      └─ commit_string("ñ") ──────────▶ aplicación
```

Es un *input method* de Wayland, el mismo tipo de programa que fcitx5 o ibus, y usa tres
protocolos:

1. **`zwp_input_method_v2`**: cuando una aplicación activa un campo de texto (text-input-v3),
   el compositor avisa con `activate`, y el programa pide la captura del teclado
   (`grab_keyboard`). Con `deactivate` la suelta. Fuera de un campo de texto no intercepta
   nada.
2. **`zwp_virtual_keyboard_v1`**: la captura se queda con todas las teclas, así que las que no
   le interesan las reenvía al instante a la aplicación por un teclado virtual con el mismo
   keymap que el real.
3. **`zwp_input_popup_surface_v2`**: una superficie que el compositor pone junto al cursor de
   texto. Ahí se dibuja el popup con cairo y pango. La variante elegida se escribe con
   `commit_string`.

Por dentro es una máquina de estados (`enum Mode`):

- `Idle`: las teclas se reenvían tal cual.
- `Pending`: se presionó una letra con variantes y todavía **no** se reenvió. Si se suelta
  antes del retardo, se reenvía presionar + soltar. Si llega otra tecla o cambian los
  modificadores, se reenvía primero la letra. Si pasa el tiempo, se abre el popup.
- `Popup`: las teclas eligen la variante.

Las teclas cuya pulsación no se reenvió se recuerdan (`swallowed`) para no reenviar tampoco su
liberación. Cualquier otra liberación sí se reenvía, para que no queden teclas "pegadas".

## Limitaciones

- **Solo funciona en aplicaciones que hablan text-input-v3**, como foot, las de GTK o Firefox.
  En aplicaciones X11 (por xwayland-satellite) no hace nada, y en Chromium o Electron solo si
  se lanzan con `--enable-wayland-ime`.
- **Necesita un compositor con `zwp_input_method_v2` y `zwp_virtual_keyboard_v1`.** Si falta
  alguno, se cierra con un error que dice cuál. GNOME y KDE Plasma no tienen input-method-v2.
- **Solo puede haber un input method a la vez.** Si ya corren ibus o fcitx5, el compositor
  rechaza este y el programa sale con un mensaje.
- Mantener presionada una letra con variantes ya no la repite (`aaaa…`): en su lugar sale el
  popup.
- El popup no responde al mouse; se elige con el teclado.
- Las variantes y los colores se cambian en el código y hay que compilar de nuevo.

## Qué se probó

- **En niri 26.04, dentro de un compositor headless privado** (el montaje de `demo/`, con foot
  1.27 como aplicación, distribución `us`): todo lo que muestran las capturas, y además `Shift`
  + `n` → `Ñ`, `Esc`, `Backspace`, otra tecla con el popup abierto, las flechas `↑` `↓`, un
  número sin variante, y una letra todavía presionada cuando llega la siguiente.
- **En mi escritorio**, con niri en Fedora (aarch64), donde arranca con la sesión.
- **La compilación**, en contenedores de Fedora 44, Ubuntu 26.04 y Debian 13, con el instalador
  de mis dotfiles.

Sin probar: otros compositores (sway, por ejemplo, tiene los dos protocolos y debería servir,
pero no lo comprobé), aplicaciones GTK, Qt o Firefox dentro del montaje de
prueba, `--delay`, Ctrl/Alt/Super (eso sale de leer el código) y el choque con ibus o fcitx5.

## Sobre las capturas

Son cuadros reales tomados por `demo/capture.sh` sin tocar ninguna sesión gráfica: un
`weston --backend=headless` privado, dentro un niri anidado, dentro otro niri anidado con foot y
`no-tengo-enie`, todo con su propio `XDG_RUNTIME_DIR` y su propio `HOME`. Las teclas las manda
`demo/inject` (un teclado virtual con distribución `us`) al niri de afuera, que se las pasa al
de adentro como teclado normal; el porqué de los dos niri está explicado al principio del
script. Las teclas de la escena están en `demo/scene.keys`.

## Ideas para ampliarlo

- Clic en el popup: pedir `wl_pointer` al `wl_seat` y escuchar `button` sobre la superficie del
  popup; la celda es `(x - pad) / (cell_w + gap)`.
- Leer la tabla de un archivo (por ejemplo `~/.config/no-tengo-enie.toml`) en vez de compilarla.
- Una tecla para activarlo y desactivarlo: escuchar `SIGUSR1` y, mientras esté desactivado, no
  pedir la captura en `apply_done()`. En niri:
  `Mod+Alt+A { spawn "pkill" "-USR1" "no-tengo-enie"; }`.
- Un servicio de systemd con `Restart=on-failure` en lugar de `spawn-at-startup`.

## Si algo va mal

- **No sale el popup:** revisa que el programa esté corriendo (`pgrep -a no-tengo-enie`) y mira
  su log. Prueba en foot o en un campo de texto de Firefox, que seguro soportan text-input-v3.
- **El teclado hace cosas raras en un campo de texto:** `pkill -x no-tengo-enie` lo devuelve
  todo a la normalidad al instante.

## Licencia

MIT. Ver [LICENSE](LICENSE).
