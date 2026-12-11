# JeraMath

Diagramas de bloques, simulación y scripts de matrices **en Android** (probado para Galaxy A54 y
Galaxy Tab S9 FE), escrito en Rust con egui. No necesita conexión ni permisos.

| Parte | Qué hace |
|---|---|
| **Modelo** | Editor táctil de bloques con biblioteca; al tocar un bloque se abren sus parámetros con la señal que genera (o su respuesta al escalón) y sus valores; al tocar un osciloscopio se abre su gráfica. Bloques: fuentes (constante, escalón, rampa, seno, pulsos, reloj), ganancia, suma, producto, función f(u), integrador, derivada, función de transferencia, PID, retardo, **sistema LTI** (cualquier `tf`/`zpk`/`ss` del espacio de trabajo), saturación, **retenedor de orden cero, retardo unitario 1/z y función de transferencia en z**, y osciloscopio. ▶ Simular usa Runge–Kutta 4 de paso fijo; los bloques discretos actúan cada Ts. |
| **Editor** | Scripts `.m` con números de línea y colores, con funciones (`function … end`), `@(x)`, structs, celdas, complejos, `switch`, `try`. |
| **Ventana de comandos** | Indicador `>>`, salida con el formato habitual (`x = 5`, matrices en columnas, `error: …`), historial, y al lado el espacio de trabajo (nombre, valor, clase) y la carpeta actual. |
| **Gráficas** | Figuras con `subplot`, escalas logarítmicas, marcadores, `stem`/`stairs`, leyendas; arrastrar, pellizcar, doble toque. Cada figura y cada osciloscopio tiene su ventana (pestañas en el móvil) con ajustes: color, grosor y nombre de cada línea, límites y escala de los ejes, rejilla y títulos. |

### Comandos por asignatura

Además de lo de control: estadística (`mean`, `std`, `prctile`, `normcdf`, `tinv`, `binopdf`, `ttest`, `anova1`, `fitlm`, `boxplot`…), álgebra y cálculo simbólico (`det`, `inv`, `jacobian`, `hessian`, `dsolve`, `fourier`, matrices simbólicas), `linprog`, gráficas 3D (`plot3`, `mesh`, `surf`), `input`, robótica al estilo de los libros (`rotx`, `transl`, `Link`, `SerialLink`, `fkine`, `ikine`, `jacob0`, `jtraj`, `ctraj`, `mdl_puma560`), `pidtune` con regla propia y `sim`/`set_param` sobre los modelos guardados en la app.

## Funciones de control y de la carrera

| Tema | Funciones |
|---|---|
| Modelos | `tf`, `zpk`, `ss`, `filt`, `tf('s')`, `tf('z', T)`, `'InputDelay'`, `tfdata`, `zpkdata`, `ssdata`, `tf2ss`, `ss2tf`, `tf2zp`, `zp2tf`, `ss2ss`, `canon` |
| Conexión | `series`, `parallel`, `feedback`, `minreal`, `append`, `[G1 G2; G3 G4]`, `+ - * / ^` |
| Discreto | `c2d` (`zoh`, `foh`, `tustin`, `prewarp`, `matched`, `impulse`), `d2c`, `pade`, `dstep`, `dimpulse`, `dlsim` |
| Tiempo | `step`, `impulse`, `initial`, `lsim`, `stepinfo`, `dcgain`, `damp`, `pole`, `zero`, `isstable` |
| Frecuencia | `bode`, `bodemag`, `margin`, `allmargin`, `nyquist`, `nichols`, `freqresp`, `evalfr`, `bandwidth` |
| Lugar de las raíces | `rlocus`, `pzmap`, `sgrid`, `zgrid` |
| Espacio de estados | `ctrb`, `obsv`, `place`, `acker`, `lqr`, `dlqr`, `lqry`, `lqe`, `kalman`, `estim`, `reg`, `lyap`, `dlyap`, `gram` |
| Simbólico | `syms`, `laplace`, `ilaplace`, `ztrans`, `iztrans`, `diff`, `int`, `subs`, `simplify`, `expand`, `factor`, `partfrac`, `numden`, `sym2poly`, `poly2sym`, `solve`, `limit`, `taylor`, `fplot` |
| Álgebra | `eig` (con vectores), `svd`, `inv`, `det`, `rank`, `norm`, `cond`, `pinv`, `null`, `expm`, `logm`, `sqrtm`, `lu`, `qr`, `chol`, `rref`, `kron`, `\` |
| Numérico | `roots`, `poly`, `conv`, `deconv`, `residue`, `polyfit`, `polyval`, `polyder`, `polyint`, `ode45`, `ode23`, `fzero`, `fminsearch`, `fminbnd`, `integral`, `trapz`, `interp1` |

Escribe `help` en la consola para ver las más de 400 funciones.

## Scripts hechos en el ordenador

Copia el `.m` a `Android/data/io.github.helionacon.jeralab/files/JeraMath/scripts` de la tablet o el móvil (por cable USB, o con la app de archivos) y aparece en «Carpeta actual». Se leen los
archivos guardados en UTF-8 o en la codificación antigua de Windows, con sus saltos de línea, y un script puede llamar a funciones guardadas en
otros `.m` de la misma carpeta. En Ejemplos → Sistemas robotizados hay doce programas completos de la asignatura (cinemática directa e inversa,
jacobiana simbólica, cadenas de transformaciones, interpoladores y trayectorias), que piden sus datos al ejecutarse; uno, `dibujo_pos`, trae
deslizadores y un desplegable que mueven el brazo en la figura. El menú MODELO trae 22 modelos de bloques de ejemplo. Las trayectorias por varios puntos usan `mstraj`, y un bucle con `cla`/`plot` y `pause` se reproduce como animación en la figura. Cada figura se puede guardar como PNG (botón «Guardar PNG» → carpeta exportados) y, al tocarla, muestra el valor del punto más cercano.

Las figuras admiten controles interactivos (`uicontrol`): deslizadores, desplegables (`popupmenu`), botones, casillas y cuadros de texto `edit` con
su `Callback`; al cambiarlos (o escribir en un `edit` y pulsar Intro) se ejecuta su función y se redibuja. El editor comenta y descomenta las líneas
seleccionadas con el botón «% Comentar», el menú del botón derecho o Ctrl+R / Ctrl+T.

## Descargar

Cada cambio en `main` publica el APK en la pre-release
[«ultima»](../../releases/tag/ultima). En el móvil o la tableta descarga
`jeramath-…-android-aarch64.apk` y ábrelo (Android pedirá permitir instalar desde el navegador
o el gestor de archivos).

Si el repositorio tiene los secretos `ANDROID_KEYSTORE_BASE64` y `ANDROID_KEYSTORE_PASSWORD`, el
APK se firma siempre con la misma clave y cada versión se instala encima de la anterior; sin
ellos se firma con una clave de depuración nueva y hay que desinstalar antes.

Los archivos se guardan en `Android/data/io.github.helionacon.jeralab/files/JeraMath/` (sin ningún permiso)
(`diagramas/*.ocd.json`, `scripts/*.m`, `exportados/*.csv`); desde el PC por USB se pueden copiar
ahí scripts `.m`.

## Lo que aún no hace

- Simbólico con letras: funciona en `laplace`, `ilaplace`, `ztrans`, `solve` (grados 1 y 2), `int`, `coeffs` y `collect` para las formas de las tablas; no en `dsolve`, `iztrans`, `fourier` ni `partfrac`, y los resultados no siempre salen simplificados.
- Linealizar un modelo de bloques (`linmod`).
- Abrir modelos de otros programas de diagramas de bloques y archivos `.mat` binarios: el formato de los modelos es propio (JSON).
- Los archivos (scripts, modelos, resultados) viven en `Android/data/io.github.helionacon.jeralab/files/JeraMath`; se llegan por USB y, en Samsung, desde «Mis archivos».

- Herramientas interactivas (`sisotool`, `pidTuner`, pinchar en `rlocfind`), dinámica de robots, arrays de 3 dimensiones, curvas de nivel y guardar figuras en archivo.

Ya no son límites: matrices simbólicas, complejos en expresiones simbólicas, `tf` de varias entradas y salidas (se guarda en `ss`), retardos dentro de un lazo (se aproximan por Padé, con aviso) e `input` (la app pregunta en un cuadro).

## Desarrollo

```sh
cargo test                                                    # motor + app
cargo run -p jeralab --bin jeralab-preview -- --device a54   # o --device tab
packaging/android/package.sh                                  # APK (SDK, NDK, cargo-ndk, Gradle)
```

- `crates/engine`: sin interfaz. `mlang` (lexer, parser, intérprete, funciones, complejos,
  álgebra lineal), `control` (sistemas LTI, respuestas, frecuencia, diseño, discretización),
  `sym` (cálculo simbólico), `lti`, `diagram` (modelo y ejemplos), `sim`.
- `apps/jeralab`: la app egui (`canvas.rs` editor, `plot.rs` gráficas) y su entrada Android.

El intérprete está escrito desde la documentación pública del lenguaje; no usa ni incluye código
de GNU Octave ni de ningún otro programa. Licencia MIT o Apache-2.0.

## Manual

El manual de uso, con la referencia de funciones y los ejemplos por asignatura, está en [docs/manual/JeraMath - Manual de uso.pdf](docs/manual/JeraMath%20-%20Manual%20de%20uso.pdf). Se genera con `python3 docs/manual/make_manual.py`.
