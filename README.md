# no-tengo-enie

*English:* hold a key down and pick the accented version from a popup (`n` → `ñ`, `e` → `é`,
`?` → `¿`), like on a phone or on macOS. It's a Wayland input method: I use it on niri, and it
also works on sway, labwc, river, Wayfire and COSMIC. The rest is in Spanish.

Mi teclado es estadounidense y no tiene `ñ`. No quería cambiar la distribución ni aprenderme la
tecla Compose, así que armé esto: mantengo apretada la letra y elijo la variante, igual que en
el celular.

![Mantener ?, n y e](img/demo.gif)

Lo uso en [niri](https://github.com/YaLTeR/niri). Necesita un compositor que tenga
`zwp_input_method_v2` y `zwp_virtual_keyboard_v1`. Lo probé en estos, escribiendo en foot y
eligiendo variantes con los números, las flechas y `Esc`:

| Compositor | ¿Anda? |
|---|---|
| niri 26.04 | Sí |
| sway 1.11 | Sí |
| labwc 0.9.6 | Sí |
| river-classic 0.3.17 | Sí |
| COSMIC (cosmic-comp 1.12) | Sí |
| Wayfire 0.10.1 | Sí, pero hay que activarle `enable_input_method_v2` (más abajo) |
| cage 0.3.1, weston 15, KWin 6.8 (Plasma) | No, les falta `zwp_input_method_v2` |

En GNOME tampoco. Hyprland y el river nuevo (0.4 en adelante) tienen los dos protocolos, así
que debería andar, pero no los pude probar. Salvo niri, que es el que uso todos los días, las
pruebas fueron en sesiones anidadas y sin pantalla, no en un escritorio de verdad.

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

En los demás va donde arranquen sus programas: `exec no-tengo-enie` en la config de sway,
`no-tengo-enie &` en `~/.config/labwc/autostart`, `riverctl spawn no-tengo-enie` en el `init`
de river. En Wayfire, además, hay que prender el protocolo en `wayfire.ini`:

```ini
[workarounds]
enable_input_method_v2 = true

[autostart]
enie = no-tengo-enie
```

Si el teclado hace algo raro, `pkill -x no-tengo-enie` y vuelve todo a la normalidad.

## Cambiarle cosas

La única opción es `--delay MS` (por defecto 400), el tiempo que hay que mantener la tecla.

Las letras, los colores, la fuente y el tamaño del popup están en `src/config.rs` y hay que
recompilar. Para agregar variantes, una línea en `ACCENTS`:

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

Las capturas de arriba están hechas en un niri de prueba sin pantalla, no en mi escritorio.

## Licencia

MIT. Ver [LICENSE](LICENSE).
