# no-tengo-enie

*English:* hold a key down and pick the accented version from a popup (`n` → `ñ`, `e` → `é`,
`?` → `¿`), like on a phone or on macOS. It's a Wayland input method, made for niri. The rest
is in Spanish.

Mi teclado es estadounidense y no tiene `ñ`. No quería cambiar la distribución ni aprenderme la
tecla Compose, así que armé esto: mantengo apretada la letra y elijo la variante, igual que en
el celular.

![Mantener ?, n y e](img/demo.gif)

Funciona en [niri](https://github.com/YaLTeR/niri). Debería andar en cualquier compositor que
tenga `zwp_input_method_v2` y `zwp_virtual_keyboard_v1` (sway, por ejemplo), pero solo lo probé
en niri. En GNOME y KDE no.

Aviso: el código lo escribió Claude Code a partir de lo que le fui pidiendo. Lo uso en mi
escritorio, pero es un programa que se queda con tu teclado, así que si desconfías, léelo: es un
solo archivo, `src/main.rs`, de unas 580 líneas.

## Cómo se usa

Tocar una letra y soltarla escribe la letra, como siempre. Si la mantienes más de 400 ms aparece
el popup junto al cursor. Con Shift salen las mayúsculas.

![Las variantes de la e](img/variants.png)

Con el popup abierto:

- `1` a `9` escribe esa variante.
- Las flechas o `Tab` mueven la selección, `Enter` la escribe.
- `Esc` escribe la letra normal.
- `Backspace` cierra sin escribir nada.
- Cualquier otra tecla escribe la letra normal y sigue de largo.

Lo que trae:

| Letra | Variantes |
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

Dos cosas que se notan al usarlo. La letra aparece cuando la sueltas y no cuando la aprietas,
porque hasta entonces no se sabe si la ibas a mantener (macOS hace lo mismo). Y esas letras ya
no se repiten al dejarlas apretadas: en vez de `aaaa` sale el popup.

Con Ctrl, Alt o Super apretados no hace nada, así que los atajos siguen igual.

## Instalación

Necesitas Rust 1.85 o más nuevo, `pkg-config` y las cabeceras de libxkbcommon, cairo y pango.
En Fedora:

```sh
sudo dnf install gcc pkgconf-pkg-config wayland-devel libxkbcommon-devel cairo-devel cairo-gobject-devel pango-devel glib2-devel
```

En Debian/Ubuntu son `build-essential pkg-config libwayland-dev libxkbcommon-dev libcairo2-dev
libpango1.0-dev libglib2.0-dev`, y en Arch `base-devel pkgconf wayland libxkbcommon cairo pango`.

```sh
git clone https://github.com/sl33pii/no-tengo-enie.git
cd no-tengo-enie
cargo build --release --locked
install -m755 target/release/no-tengo-enie ~/.local/bin/
```

Pruébalo primero desde una terminal (`no-tengo-enie`, y `Ctrl+C` para cortarlo). Si te gusta,
que arranque con niri, en `~/.config/niri/config.kdl`:

```kdl
spawn-at-startup "no-tengo-enie"
```

Si el teclado hace algo raro, `pkill -x no-tengo-enie` y vuelve todo a la normalidad.

## Cambiarle cosas

La única opción es `--delay MS` (por defecto 400), el tiempo que hay que mantener la tecla.

Las letras, los colores y la fuente están al principio de `src/main.rs` y hay que recompilar.
Para agregar variantes, una línea en `TABLE`:

```rust
('l', &["ł"]),
```

## Lo que no hace

- En aplicaciones X11 no funciona. En Chromium y Electron solo si las lanzas con
  `--enable-wayland-ime`. En foot, GTK y Firefox sí.
- No convive con ibus ni fcitx5: Wayland admite un solo input method a la vez.
- El popup no se puede clickear, se elige con el teclado.

## Cómo funciona, en corto

Es un input method, lo mismo que fcitx5 o ibus pero mínimo. Cuando entras a un campo de texto
le pide el teclado al compositor. Las teclas que no le interesan las reenvía al instante por un
teclado virtual. Las que tienen variantes las retiene hasta saber si las soltaste o las
mantuviste, y la variante elegida la escribe con `commit_string`.

Las capturas de arriba salen de `demo/capture.sh`, que levanta un niri de prueba sin pantalla
para no tener que sacarle fotos a mi escritorio.

Antes se llamaba accent-hold.

## Licencia

MIT. Ver [LICENSE](LICENSE).
