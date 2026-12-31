# Code by other people / Código de otras personas

Vampire includes these libraries in [`lib/third_party`](lib/third_party). The full text of each license is in its own file or next to it. Exported games carry `LICENCIAS.txt`, with the ones they use.

Vampire incluye estas bibliotecas en [`lib/third_party`](lib/third_party). El texto completo de cada licencia está en su mismo archivo o al lado. Los juegos exportados llevan `LICENCIAS.txt`, con las que usan.

| Files / Archivos | For / Para | By / De | License / Licencia |
|---|---|---|---|
| `stb_*.h` | JPG, PNG, OGG, fonts / tipografías | [Sean Barrett](https://github.com/nothings/stb) | MIT, public domain / dominio público |
| `dr_mp3.h`, `dr_flac.h` | MP3, FLAC | [David Reid](https://github.com/mackron/dr_libs) | MIT-0, public domain / dominio público |
| `simplewebp.h` | WebP | [Miku AuahDark](https://github.com/MikuAuahDark/simplewebp) | BSD-3-Clause |
| `nanosvg.h`, `nanosvgrast.h` | SVG | [Mikko Mononen](https://github.com/memononen/nanosvg) | zlib |
| `ufbx.h`, `ufbx_code.h` | FBX | [Samuli Raivio](https://github.com/ufbx/ufbx) | MIT, public domain / dominio público |
| `pl_mpeg.h` | MPEG-1 | [Dominic Szablewski](https://github.com/phoboslab/pl_mpeg) | MIT |
| `minih264e.h`, `minimp4.h` | MP4 | [lieff](https://github.com/lieff) | CC0 |
| `tsf.h`, `tml.h` | SoundFont, MIDI | [Bernhard Schelling](https://github.com/schellingb/TinySoundFont) | MIT, zlib |
| `monocypher.h`, `monocypher_code.h` | Encryption / Cifrado | [Loup Vaillant](https://github.com/LoupVaillant/Monocypher) | BSD-2-Clause, CC0 |
| `openxr.h`, `openxr_platform_defines.h` | Virtual reality / Realidad virtual | [Khronos Group](https://github.com/KhronosGroup/OpenXR-SDK) | Apache-2.0, MIT |

Also / Además:

- `runtime/math.c` comes from the FreeBSD math library / viene de la biblioteca matemática de FreeBSD, Copyright (C) 1993 Sun Microsystems, Inc.
- Windows and sound use / La ventana y el sonido usan [SDL 3](https://libsdl.org), zlib license / licencia zlib. The installer brings it / La trae el instalador.
- `vampire setup` downloads / baja [Zig](https://ziglang.org), as C compiler / como compilador de C, MIT license / licencia MIT.
