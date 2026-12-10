# OctaveCraft

Diagramas de bloques, simulación y scripts de matrices **en Android** (probado para Galaxy A54 y
Galaxy Tab S9 FE), escrito en Rust con egui. No necesita conexión ni permisos.

| Página | Qué hace |
|---|---|
| **Diagrama** | Editor táctil de bloques: fuentes (constante, escalón, rampa, seno, pulsos, reloj), ganancia, suma, producto, función f(u), integrador, derivada, función de transferencia, PID, retardo, saturación y osciloscopio. ▶ Simular usa Runge–Kutta 4 de paso fijo. |
| **Script** | Editor de scripts `.m`: matrices, rangos, índices, `if`/`for`/`while` y unas 150 funciones (`inv`, `det`, `roots`, `poly`, `conv`, `polyfit`, `linspace`, `fprintf`, `plot`, `step`, `impulse`, `lsim`…). |
| **Consola** | Una orden cada vez, con historial y lista de variables. |
| **Gráficas** | Lo que registran los osciloscopios y las figuras de los scripts; arrastrar, pellizcar, doble toque. |

Diagramas y scripts comparten el espacio de trabajo: un parámetro de bloque puede ser `K` o
`[1 2*z 1]`, y al simular quedan `t_sim` y una matriz por osciloscopio (una columna por entrada).

## Descargar

Cada cambio en `main` publica el APK en la pre-release
[«ultima»](../../releases/tag/ultima). En el móvil o la tableta descarga
`octavecraft-…-android-aarch64.apk` y ábrelo (Android pedirá permitir instalar desde el navegador
o el gestor de archivos).

Los archivos se guardan en `Android/data/io.github.helionacon.octavecraft/files/`
(`diagramas/*.ocd.json`, `scripts/*.m`, `exportados/*.csv`); desde el PC por USB se pueden copiar
ahí scripts `.m`.

## Lo que aún no hace

- Números complejos y funciones definidas por el usuario (`function`).
- Abrir modelos de otros programas de diagramas de bloques: el formato es propio (JSON).
- Elegir archivos con el selector de Android: por ahora se usa la carpeta de la app.

## Desarrollo

```sh
cargo test                                                    # motor + app
cargo run -p octavecraft --bin octavecraft-preview -- --device a54   # o --device tab
packaging/android/package.sh                                  # APK (SDK, NDK, cargo-ndk, Gradle)
```

- `crates/engine`: sin interfaz. `mlang` (lexer, parser, intérprete, funciones), `lti`
  (función de transferencia → espacio de estados), `diagram` (modelo y ejemplos), `sim`.
- `apps/octavecraft`: la app egui (`canvas.rs` editor, `plot.rs` gráficas) y su entrada Android.

El intérprete está escrito desde la documentación pública del lenguaje; no usa ni incluye código
de GNU Octave ni de ningún otro programa. Licencia MIT o Apache-2.0.
