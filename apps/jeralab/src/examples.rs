//! Help by example: for each subject of the degree, short sessions of commands as they are typed
//! at the prompt, each with what it does. An example can be run (its commands go through the
//! command window one by one, as if typed) or sent to the editor as a script.

use egui::{Color32, RichText};

use crate::icons::{self, Icon};
use crate::theme;

/// One command and what it does.
pub(crate) type Line = (&'static str, &'static str);

pub(crate) struct Example {
    pub title: &'static str,
    pub lines: &'static [Line],
}

pub(crate) struct Subject {
    pub name: &'static str,
    pub about: &'static str,
    pub examples: &'static [Example],
}

/// A whole program kept as its file: its name, what it does, what to answer when it asks, and
/// its text.
pub(crate) struct Program {
    pub name: &'static str,
    pub about: &'static str,
    pub source: &'static str,
}

macro_rules! program {
    ($name:literal, $about:literal) => {
        Program { name: $name, about: $about, source: include_str!(concat!("../assets/robotizados/", $name, ".m")) }
    };
}

/// The user's own programs of the robotics course. They ask for their data as they run.
pub(crate) const ROBOT_PROGRAMS: &[Program] = &[
    program!("tcts", "Teoremas del seno y del coseno: calcula un lado o un ángulo de un triángulo."),
    program!("Calculo_angulos_eslabones", "Cinemática inversa de un brazo de 2 eslabones: las dos soluciones (codo abajo y codo arriba)."),
    program!("calc_jaco", "Jacobiana simbólica a partir de funciones escritas con s1, c12…; opcionalmente la evalúa."),
    program!("R_T_V3", "Matriz homogénea de una cadena como R(z,t1)*T(x,l1)*R(z,t2)*T(x,l2), paso a paso y abreviada (c12, s12)."),
    program!("EvalAngle_R_T_V3", "La misma cadena de transformaciones, y además su valor con números."),
    program!("Interpolador_cubico_o_lineal", "Interpolador lineal o cúbico de una articulación: posición, velocidad y aceleración."),
    program!(
        "Interpolador_cubico_o_lineal_comprobador",
        "El interpolador, con consulta de q, dq y ddq en el instante que escribas («fin» para salir)."
    ),
    program!("interpolador_graficado", "Trayectoria de un brazo de 2 eslabones entre puntos o ángulos, con el brazo dibujado."),
    program!("interpolador_graficado_no_confirm", "Trayectoria de 2 eslabones con consulta de posición, velocidad y aceleración."),
    program!("interpolador_graficado_2_3eslab", "Trayectoria de un brazo de 2 o 3 eslabones, con consulta de ángulos."),
    program!("calculateForwardKinematics", "Cinemática directa e inversa de 2 o 3 eslabones a lo largo de una trayectoria."),
    program!(
        "dibujo_pos",
        "Brazo de 2 eslabones con L1, L2, θ1 y θ2: lo dibuja con sus ejes. Los deslizadores no se mueven aquí; muestra la posición inicial."
    ),
];

/// Exam programs of digital control, solved and commented section by section.
pub(crate) const CXC_PROGRAMS: &[Program] = &[
    Program {
        name: "ep2_parcial",
        about: "Segundo parcial resuelto: lazo con tres muestreadores, desplazamiento en z y aliasing, y Ragazzini con su ecuación en diferencias.",
        source: include_str!("../assets/cxc/ep2_parcial.m"),
    },
    Program {
        name: "ep2_practicas",
        about: "Examen de prácticas 2: convolución con índices y forma directa II traspuesta frente a H(z), también como modelo de bloques.",
        source: include_str!("../assets/cxc/ep2_practicas.m"),
    },
];

/// The programs shown after the examples of a subject.
pub(crate) fn programs_of(subject: &Subject) -> &'static [Program] {
    match subject.name {
        "Sistemas robotizados" => ROBOT_PROGRAMS,
        "Control por computador" => CXC_PROGRAMS,
        _ => &[],
    }
}

/// A lowercase ASCII slug of a name: accents are folded, and every run of other characters
/// becomes a single '-'. Used to address a subject or program from a link.
pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in s.chars() {
        let c = match ch {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            other => other,
        };
        if c.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
            pending_dash = false;
        } else {
            pending_dash = true;
        }
    }
    out
}

/// The script a deep-link slug points to: a robotics program by its file name, or a subject's
/// example — `<subject-slug>` for its first example, `<subject-slug>.<n>` for the n-th (1-based).
/// Returns the script's name (without .m) and its source text, ready for the editor.
pub fn resolve(slug: &str) -> Option<(String, String)> {
    let want = slug.trim();
    if let Some(p) = ROBOT_PROGRAMS.iter().chain(CXC_PROGRAMS).find(|p| slugify(p.name) == slugify(want)) {
        return Some((p.name.to_string(), p.source.to_string()));
    }
    let (subject, idx) = match want.rsplit_once('.') {
        Some((s, n)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => (s, n.parse::<usize>().unwrap_or(1).saturating_sub(1)),
        _ => (want, 0),
    };
    let subject_slug = slugify(subject);
    let s = SUBJECTS.iter().find(|s| slugify(s.name) == subject_slug)?;
    let e = s.examples.get(idx)?;
    Some((e.title.to_lowercase().replace(' ', "_"), e.script()))
}

pub(crate) enum Action {
    Run,
    Edit,
    Close,
}

pub(crate) const SUBJECTS: &[Subject] = &[
    Subject {
        name: "Básicos",
        about: "Lo que aparece en cualquier práctica: vectores, matrices, bucles, funciones y gráficas.",
        examples: &[
            Example {
                title: "Vectores y matrices",
                lines: &[
                    ("x = 0:0.25:1", "vector: empieza en 0, suma 0,25, para en 1"),
                    ("t = linspace(0,1,5)", "5 puntos repartidos entre 0 y 1"),
                    ("A = [1 2; 3 4]", "matriz 2x2: el ; salta de fila"),
                    ("A'", "traspuesta"),
                    ("A.*A", "con punto: casilla a casilla"),
                    ("A*A", "sin punto: producto de matrices"),
                    ("[f,c] = size(A)", "filas y columnas"),
                    ("idx = find([0.2 0.5 0.95 1] > 0.9, 1)", "posición del primer valor > 0,9"),
                ],
            },
            Example {
                title: "Bucles, condiciones y funciones",
                lines: &[
                    ("f = @(x) x.^2 - 3;", "función anónima; el ; oculta la salida"),
                    ("f(2)", "la evalúa en x = 2"),
                    ("s = 0; for k = 1:10, s = s + k; end, s", "suma 1 + 2 + … + 10"),
                    ("n = 0; while 2^n < 1000, n = n + 1; end, n", "primera potencia de 2 que pasa de 1000"),
                    ("if mod(n,2) == 0, disp('par'), else, disp('impar'), end", "condición"),
                    ("fprintf('V = %.2f V\\n', 1.6)", "imprime con 2 decimales"),
                ],
            },
            Example {
                title: "Gráficas 2D y 3D",
                lines: &[
                    ("t = linspace(0,2*pi,200);", "200 instantes entre 0 y 2π"),
                    ("figure; plot(t, sin(t), 'r--', t, cos(t), 'b'); grid on", "dos curvas en la misma figura"),
                    ("xlabel('t (s)'); ylabel('y'); title('Seno y coseno'); legend('sin','cos')", "rótulos"),
                    ("figure; subplot(2,1,1); plot(t, sin(t)); subplot(2,1,2); stem(0:10, (0:10).^2)", "dos gráficas en una ventana"),
                    ("[X,Y] = meshgrid(-2:0.2:2);", "rejilla para una superficie"),
                    ("figure; surf(X, Y, X.^2 - Y.^2)", "superficie z = x² − y²"),
                ],
            },
        ],
    },
    Subject {
        name: "Matemáticas I",
        about: "Álgebra lineal: sistemas, determinantes, rango, autovalores y programación lineal.",
        examples: &[
            Example {
                title: "Sistema de ecuaciones",
                lines: &[
                    ("A = [1 2; 3 4]; b = [5; 11];", "x + 2y = 5 ; 3x + 4y = 11"),
                    ("det(A)", "determinante: 1·4 − 2·3"),
                    ("rank(A), rank([A b])", "Rouché-Frobenius: rangos iguales, compatible"),
                    ("x = A\\b", "solución del sistema"),
                    ("rref([A b])", "Gauss-Jordan: la última columna es la solución"),
                    ("inv(A)", "inversa (existe porque det ≠ 0)"),
                ],
            },
            Example {
                title: "Autovalores y vectores",
                lines: &[
                    ("[V,D] = eig([2 1; 1 2])", "autovectores (columnas de V) y autovalores (diagonal de D)"),
                    ("null([1 1; 1 1])", "núcleo de una matriz singular"),
                    ("u = [1 0 0]; v = [0 1 0];", "dos vectores"),
                    ("dot(u,v), cross(u,v), norm([3 4])", "producto escalar, vectorial y módulo"),
                ],
            },
            Example {
                title: "Programación lineal",
                lines: &[
                    ("f = [-3; -5];", "maximizar 3x + 5y es minimizar −3x − 5y"),
                    ("A = [1 0; 0 2; 3 2]; b = [4; 12; 18];", "restricciones A·x ≤ b"),
                    ("[x, fval] = linprog(f, A, b, [], [], [0; 0])", "óptimo con x, y ≥ 0"),
                ],
            },
            Example {
                title: "Matrices simbólicas",
                lines: &[
                    ("syms a b", "variables simbólicas"),
                    ("M = [a 1; 2 b]", "matriz con letras"),
                    ("det(M)", "determinante en función de a y b"),
                    ("inv(M)", "inversa simbólica"),
                ],
            },
        ],
    },
    Subject {
        name: "Matemáticas II",
        about: "Cálculo: límites, derivadas, integrales, Taylor y ecuaciones diferenciales.",
        examples: &[
            Example {
                title: "Límites, derivadas e integrales",
                lines: &[
                    ("syms x", "declara x como símbolo"),
                    ("limit(sin(x)/x, x, 0)", "límite cuando x → 0"),
                    ("diff(x^3, x)", "derivada"),
                    ("diff(x^3, x, 2)", "derivada segunda"),
                    ("int(x^2, x)", "primitiva"),
                    ("int(x^2, x, 0, 1)", "integral definida entre 0 y 1"),
                    ("taylor(exp(x), x, 'Order', 4)", "Taylor hasta grado 3"),
                    ("solve(x^2 - 4 == 0, x)", "raíces (ojo: doble ==)"),
                    ("factor(x^2 - 1), expand((x+1)^2)", "factorizar y desarrollar"),
                ],
            },
            Example {
                title: "Ecuaciones diferenciales",
                lines: &[
                    ("syms t y(t)", "y es una función desconocida de t"),
                    ("dsolve(diff(y,t) == -2*y)", "solución general de y' = −2y"),
                    ("dsolve(diff(y,t) == -2*y, y(0) == 1)", "con y(0) = 1"),
                    ("Dy = diff(y,t);", "para dar la condición sobre la derivada"),
                    ("ys = dsolve(diff(y,t,2) + 3*diff(y,t) + 2*y == 1, y(0) == 0, Dy(0) == 0)", "segundo orden con entrada constante"),
                    ("[tt, yy] = ode45(@(t,y) -2*y, [0 3], 1);", "la misma y' = −2y, numérica"),
                    ("figure; plot(tt, yy, 'o', tt, exp(-2*tt)); legend('ode45','exacta'); grid on", "numérica frente a exacta"),
                ],
            },
            Example {
                title: "Varias variables y cálculo numérico",
                lines: &[
                    ("syms x y", "dos variables"),
                    ("f = x^2*y + y^3;", "función de x e y"),
                    ("gradient(f, [x y])", "gradiente"),
                    ("hessian(f, [x y])", "hessiana, para clasificar extremos"),
                    ("jacobian([x*y; x + y], [x y])", "jacobiana de una función vectorial"),
                    ("fzero(@(x) cos(x) - x, 1)", "raíz numérica empezando en 1"),
                    ("integral(@(x) exp(-x.^2), 0, 1)", "integral numérica"),
                ],
            },
        ],
    },
    Subject {
        name: "Matemáticas III",
        about: "Transformadas de Laplace, Z y Fourier, fracciones simples y números complejos.",
        examples: &[
            Example {
                title: "Transformada de Laplace",
                lines: &[
                    ("syms t s", "tiempo y variable de Laplace"),
                    ("laplace(exp(-2*t))", "L{e^(−2t)}"),
                    ("laplace(t*sin(3*t))", "L{t·sen 3t}"),
                    ("laplace(heaviside(t-1))", "escalón retrasado 1 s"),
                    ("F = 1/(s*(s+1));", "una F(s)"),
                    ("ilaplace(F)", "vuelta al tiempo"),
                    ("partfrac(1/(s^2 + 3*s + 2))", "fracciones simples"),
                    ("[r,p,k] = residue(1, [1 3 2])", "lo mismo con números: residuos y polos"),
                ],
            },
            Example {
                title: "Transformada Z y Fourier",
                lines: &[
                    ("syms n z t w", "símbolos"),
                    ("ztrans(0.5^n)", "Z{0,5ⁿ}"),
                    ("iztrans(z/(z - 0.5))", "inversa"),
                    ("fourier(exp(-t^2))", "gaussiana"),
                    ("fourier(heaviside(t)*exp(-2*t))", "exponencial causal"),
                ],
            },
            Example {
                title: "Complejos y polinomios",
                lines: &[
                    ("z1 = 3 + 4i;", "un complejo"),
                    ("abs(z1), angle(z1)", "módulo y argumento (radianes)"),
                    ("real(z1), imag(z1), conj(z1)", "partes y conjugado"),
                    ("roots([1 3 2])", "raíces de s² + 3s + 2"),
                    ("poly([-2 -1])", "polinomio con esas raíces"),
                    ("polyval([1 3 2], 1)", "valor del polinomio en 1"),
                ],
            },
        ],
    },
    Subject {
        name: "Estadística",
        about: "Descriptiva, distribuciones (pdf, cdf, inv), contrastes y regresión.",
        examples: &[
            Example {
                title: "Estadística descriptiva",
                lines: &[
                    ("x = [2 4 4 5 7 8];", "una muestra"),
                    ("mean(x), median(x), mode(x)", "centralización"),
                    ("std(x), var(x), range(x), iqr(x)", "dispersión (std divide entre n−1)"),
                    ("prctile(x, [25 50 75])", "cuartiles"),
                    ("datos = randn(200,1)*2 + 10;", "200 datos normales de media 10 y desviación 2"),
                    ("figure; histogram(datos, 12)", "histograma"),
                    ("figure; boxplot(datos)", "diagrama de caja"),
                ],
            },
            Example {
                title: "Distribuciones",
                lines: &[
                    ("binopdf(3, 10, 0.2)", "P(X = 3) con X ~ B(10; 0,2)"),
                    ("binocdf(3, 10, 0.2)", "P(X ≤ 3)"),
                    ("poisscdf(2, 4)", "P(X ≤ 2) con X ~ Poisson(4)"),
                    ("normcdf(1.96)", "P(Z ≤ 1,96) en la normal estándar"),
                    ("norminv(0.975)", "el z que deja 0,975 a la izquierda"),
                    ("1 - normcdf(12, 10, 2)", "P(X > 12) con X ~ N(10; 2)"),
                    ("tinv(0.975, 9)", "t de Student para un IC del 95 % con n = 10"),
                    ("chi2inv(0.95, 3), finv(0.95, 3, 10)", "cuantiles de χ² y F"),
                ],
            },
            Example {
                title: "Contrastes de hipótesis",
                lines: &[
                    ("x = [2 4 4 5 7 8]; y = [3 5 6 7 9 9];", "dos muestras"),
                    ("[h, p, ci] = ttest(x, 4)", "¿la media de x es 4? h = 0: no se rechaza"),
                    ("[h, p] = ttest2(x, y)", "¿medias iguales?"),
                    ("[h, p] = vartest2(x, y)", "¿varianzas iguales?"),
                    ("p = anova1([1 2 3; 2 3 5; 1 3 4; 2 2 6])", "ANOVA de un factor: un grupo por columna"),
                ],
            },
            Example {
                title: "Regresión lineal",
                lines: &[
                    ("xx = 1:5; yy = [2.1 3.9 6.2 7.8 10.1];", "datos"),
                    ("p = polyfit(xx, yy, 1)", "recta y = p(1)·x + p(2)"),
                    ("R = corrcoef(xx, yy); r = R(1,2)", "coeficiente de correlación"),
                    ("fitlm(xx, yy)", "informe completo: coeficientes, errores, R²"),
                    ("figure; scatter(xx, yy); hold on; plot(xx, polyval(p, xx)); hold off; grid on", "nube de puntos y recta"),
                ],
            },
        ],
    },
    Subject {
        name: "Circuitos y Electrotecnia",
        about: "Nudos y mallas como sistemas lineales, fasores con complejos, transitorios y filtros.",
        examples: &[
            Example {
                title: "Método de nudos",
                lines: &[
                    ("G = [1.5 -0.5; -0.5 1];", "matriz de conductancias (S)"),
                    ("I = [2; 0];", "fuentes de corriente en cada nudo (A)"),
                    ("V = G\\I", "tensiones de nudo (V)"),
                ],
            },
            Example {
                title: "Fasores y potencia",
                lines: &[
                    ("Z = 10 + 1i*2*pi*50*0.1", "R = 10 Ω en serie con L = 0,1 H a 50 Hz"),
                    ("abs(Z)", "módulo de la impedancia (Ω)"),
                    ("rad2deg(angle(Z))", "ángulo en grados (inductivo, positivo)"),
                    ("Iz = 230/Z;", "corriente con 230 V eficaces"),
                    ("S = 230*conj(Iz)", "potencia compleja S = V·I*"),
                    ("P = real(S), Q = imag(S)", "P en W, Q en var"),
                    ("fp = cos(angle(Z))", "factor de potencia"),
                    ("figure; compass([230/50, Iz*5])", "diagrama fasorial (tensión y corriente a escala)"),
                    ("VL = sqrt(3)*230", "trifásica: tensión de línea"),
                ],
            },
            Example {
                title: "Transitorio RC y filtro",
                lines: &[
                    ("R = 1e3; C = 1e-6; E = 5;", "1 kΩ, 1 µF, 5 V"),
                    ("tau = R*C", "constante de tiempo"),
                    ("[t, v] = ode45(@(t,v) (E - v)/(R*C), [0 5*tau], 0);", "carga del condensador"),
                    ("figure; plot(t*1000, v); grid on; xlabel('t (ms)'); ylabel('v_C (V)')", "curva de carga"),
                    ("w = logspace(1, 5, 200);", "frecuencias de 10 a 100 000 rad/s"),
                    ("figure; freqs(1, [R*C 1], w)", "respuesta del filtro paso bajo RC"),
                ],
            },
        ],
    },
    Subject {
        name: "Regulación automática",
        about: "Crear el sistema y analizarlo: respuesta temporal, lugar de las raíces y Bode.",
        examples: &[
            Example {
                title: "Sistema y lazo cerrado",
                lines: &[
                    ("G = tf(10, [1 3 2])", "función de transferencia"),
                    ("T = feedback(G, 1)", "lazo cerrado con realimentación unitaria"),
                    ("pole(T)", "polos del lazo cerrado"),
                    ("damp(T)", "amortiguamiento ζ y frecuencia natural ωn"),
                    ("dcgain(T)", "valor final ante escalón: error = 1 − 0,8333"),
                    ("stepinfo(T)", "Mp, tr, tp, ts"),
                    ("figure; step(T)", "respuesta al escalón"),
                ],
            },
            Example {
                title: "Otras formas y respuestas",
                lines: &[
                    ("s = tf('s');", "para escribir G(s) tal cual"),
                    ("G = 10/(s^2 + 3*s + 2);", "la misma planta"),
                    ("zpk(G)", "forma ceros-polos-ganancia"),
                    ("[A,B,C,D] = tf2ss(10, [1 3 2])", "a espacio de estados"),
                    ("figure; impulse(G)", "respuesta al impulso"),
                    ("t = 0:0.01:5;", "tiempo para la rampa"),
                    ("figure; lsim(feedback(G,1), t, t)", "respuesta a una rampa"),
                    ("[n, d] = pade(0.5, 2)", "aproximación de un retardo de 0,5 s"),
                ],
            },
            Example {
                title: "Lugar de las raíces y Bode",
                lines: &[
                    ("L = tf(1, [1 3 2 0]);", "lazo abierto con un integrador"),
                    ("figure; rlocus(L); sgrid(0.7, [])", "LDR con la recta de ζ = 0,7"),
                    ("[K, p] = rlocfind(L, -0.38+0.39i)", "ganancia para tener polos cerca de ese punto"),
                    ("routh([1 3 2 6])", "tabla de Routh con K = 6: límite de estabilidad"),
                    ("figure; bode(L)", "diagrama de Bode"),
                    ("[Gm, Pm, Wcg, Wcp] = margin(L)", "márgenes de ganancia y fase"),
                ],
            },
        ],
    },
    Subject {
        name: "Ingeniería de control",
        about: "Márgenes, Nyquist, diseño de PID, realimentación del estado, feedforward y cascada.",
        examples: &[
            Example {
                title: "Estabilidad en frecuencia",
                lines: &[
                    ("L = tf(4, [1 3 3 1])", "lazo abierto 4/(s+1)³"),
                    ("figure; margin(L)", "Bode con los márgenes marcados"),
                    ("figure; nyquist(L)", "diagrama de Nyquist"),
                    ("figure; nichols(L)", "diagrama de Nichols"),
                    ("bandwidth(feedback(L, 1))", "ancho de banda del lazo cerrado"),
                    ("evalfr(L, 1i*2)", "L(jω) en ω = 2 rad/s"),
                ],
            },
            Example {
                title: "Diseño de un PID",
                lines: &[
                    ("G = tf(10, [1 3 2]);", "planta"),
                    ("C = pid(2, 1, 0.1)", "PID a mano: Kp, Ki, Kd"),
                    ("Cpi = pidtune(G, 'PI')", "ajuste automático de un PI"),
                    ("T0 = feedback(G, 1); T1 = feedback(Cpi*G, 1);", "sin y con controlador"),
                    ("fprintf('error sin control %.3f, con PI %.3f\\n', 1 - dcgain(T0), 1 - dcgain(T1))", "el PI anula el error"),
                    ("figure; step(T0, T1, 6); legend('sin control', 'con PI'); grid on", "comparación"),
                ],
            },
            Example {
                title: "Espacio de estados",
                lines: &[
                    ("A = [0 1; -2 -3]; B = [0; 1]; C = [1 0];", "modelo"),
                    ("rank(ctrb(A, B)), rank(obsv(A, C))", "controlable y observable si el rango es 2"),
                    ("K = place(A, B, [-2+2i -2-2i])", "realimentación para esos polos"),
                    ("eig(A - B*K)", "comprobación"),
                    ("Klqr = lqr(A, B, eye(2), 1)", "control óptimo"),
                    ("Lobs = place(A', C', [-8 -9])'", "observador con polos más rápidos"),
                    ("figure; initial(ss(A - B*K, B, C, 0), [1; 0])", "respuesta desde x(0) = [1; 0]"),
                ],
            },
            Example {
                title: "Feedforward (prealimentación)",
                lines: &[
                    ("G = tf(1, [1 3 2]); C = pid(3, 2);", "planta y PI del lazo; la perturbación d entra junto al mando u"),
                    ("Sd = feedback(G, C)", "solo realimentación: de d a y es G/(1 + C·G)"),
                    ("Kff = -1;", "feedforward: se mide d y se resta del mando antes de que llegue"),
                    ("Sff = (1 + Kff)*Sd", "y/d = (1 + Kff)·G/(1 + C·G): con Kff = −1 se anula"),
                    ("S80 = (1 - 0.8)*Sd;", "si la medida de d se queda en el 80 %, queda un 20 % del efecto"),
                    (
                        "figure; step(Sd, S80, 10); legend('solo realimentación', 'feedforward al 80 %'); grid on; title('Escalón de perturbación')",
                        "el feedforward actúa antes de que se note el error",
                    ),
                    ("pole(feedback(C*G, 1))", "no cambia los polos: la estabilidad la sigue poniendo el lazo"),
                    ("open_system('feedforward')", "el mismo lazo en bloques (d a los 5 s; pon la ganancia en 0 para quitarlo)"),
                    (
                        "out = sim('feedforward'); figure; plot(out.tout, out.simout); grid on; legend('y')",
                        "con feedforward, y no se mueve cuando entra d a los 5 s",
                    ),
                ],
            },
            Example {
                title: "Control en cascada",
                lines: &[
                    ("G2 = tf(1, [0.2 1]); G1 = tf(1, [1 0]);", "parte rápida (velocidad) y parte lenta (posición)"),
                    ("C2 = pid(8, 40); C1 = 6;", "PI en el lazo interno, P en el externo"),
                    ("T2 = feedback(C2*G2, 1);", "lazo interno cerrado: rápido y con ganancia 1"),
                    ("Tc = feedback(C1*T2*G1, 1);", "cascada: de la referencia a la salida"),
                    ("Ts = feedback(C1*G2*G1, 1);", "un solo lazo con la misma P, para comparar"),
                    ("Ds = feedback(G2*G1, C1);", "un lazo: de la perturbación d (antes de G2) a y"),
                    ("Dc = feedback(G1*feedback(G2, C2), C1*C2);", "cascada: de d a y (el lazo interno la corrige antes)"),
                    (
                        "figure; step(Ds, Dc, 8); legend('un lazo', 'cascada'); grid on; title('Escalón de perturbación')",
                        "con un lazo queda 1/6 de error; en cascada vuelve a 0",
                    ),
                    ("figure; step(Ts, Tc, 8); legend('un lazo', 'cascada'); grid on; title('Escalón de referencia')", "la referencia, en los dos"),
                    ("open_system('cascada_frente_a_un_lazo')", "los dos lazos en bloques, con la misma perturbación a los 3 s"),
                    (
                        "out = sim('cascada_frente_a_un_lazo'); figure; plot(out.tout, out.simout); grid on; legend('cascada', 'un lazo')",
                        "comparación en la misma gráfica",
                    ),
                ],
            },
        ],
    },
    Subject {
        name: "Control por computador",
        about: "Sistemas discretos: discretizar, analizar en z y programar el controlador.",
        examples: &[
            Example {
                title: "Discretizar una planta",
                lines: &[
                    ("G = tf(1, [1 1]);", "planta continua 1/(s+1)"),
                    ("Gz = c2d(G, 0.1, 'zoh')", "con T = 0,1 s y retenedor de orden cero"),
                    ("Tz = feedback(Gz, 1);", "lazo cerrado discreto"),
                    ("abs(pole(Tz))", "estable si todos los polos tienen |z| < 1"),
                    ("dcgain(Tz)", "valor final (evalúa en z = 1)"),
                    ("figure; step(Tz)", "respuesta en escalera"),
                    ("figure; pzmap(Tz); zgrid", "polos en el plano z con su rejilla"),
                ],
            },
            Example {
                title: "Redes de adelanto y de atraso",
                lines: &[
                    ("s = tf('s'); G = 4/(s*(s + 2));", "planta"),
                    ("[Gm, Pm] = margin(10*G)", "con K = 10 el margen de fase es escaso"),
                    ("C1 = adelanto(G, 50, 10)", "red de adelanto por Bode, con sus pasos"),
                    ("C2 = atraso(G, 50, 10)", "red de atraso por Bode"),
                    ("figure; margin(C1*G)", "márgenes con el adelanto"),
                    ("C3 = adelanto_ldr(G, 0.5, 4)", "por el lugar de las raíces: ζ = 0,5 y ωn = 4"),
                    ("figure; rlocus(C3*G); sgrid(0.5, 4)", "el lugar pasa por el polo pedido"),
                    (
                        "figure; step(feedback(C1*G, 1), feedback(C2*G, 1), feedback(C3*G, 1), 6); legend('adelanto', 'atraso', 'adelanto LDR'); grid on",
                        "las tres respuestas",
                    ),
                ],
            },
            Example {
                title: "Lazo por nombres de señales",
                lines: &[
                    ("G = tf(4, [1 2 0]); G.InputName = 'u'; G.OutputName = 'y';", "planta: de u a y"),
                    ("C = pid(2, 1); C.InputName = 'e'; C.OutputName = 'u';", "controlador: de e a u"),
                    ("S = sumblk('e = r - y');", "sumador: e = r − y"),
                    ("T = connect(G, C, S, 'r', {'y', 'u'});", "de la referencia a la salida y al mando"),
                    ("figure; step(T, 8); grid on", "salida y esfuerzo de control"),
                ],
            },
            Example {
                title: "Controlador digital",
                lines: &[
                    ("G = tf(10, [1 3 2]); Ts = 0.05;", "planta y periodo de muestreo"),
                    ("C = pidtune(G, 'PI');", "PI continuo"),
                    ("Cz = c2d(C, Ts, 'tustin')", "PI digital por Tustin"),
                    ("Gz = c2d(G, Ts, 'zoh');", "planta discretizada"),
                    ("Tcz = feedback(Cz*Gz, 1);", "lazo digital"),
                    ("figure; step(feedback(C*G, 1), Tcz, 6); legend('continuo', 'digital'); grid on", "continuo frente a digital"),
                    ("jury([1 -1.2 0.5])", "tabla de Jury de z² − 1,2z + 0,5"),
                ],
            },
            Example {
                title: "Ecuación en diferencias",
                lines: &[
                    ("y = filter(0.5, [1 -0.6], [1 1 1 1])", "y(k) = 0,5·u(k) + 0,6·y(k−1)"),
                    ("z = tf('z', 0.1);", "para escribir G(z) tal cual"),
                    ("Gz = 0.5/(z - 0.6)", "la misma ecuación como G(z)"),
                    ("figure; rlocus(Gz); zgrid", "lugar de las raíces en z"),
                    ("Ad = [1 0.1; 0 1]; Bd = [0.005; 0.1];", "doble integrador discreto"),
                    ("K = place(Ad, Bd, [0.5 0.6])", "realimentación del estado discreta"),
                ],
            },
        ],
    },
    Subject {
        name: "Modelado y simulación",
        about: "Modelos de bloques desde la ventana de comandos y EDO sin bloques.",
        examples: &[
            Example {
                title: "Simular un modelo de bloques",
                lines: &[
                    ("open_system('lazo_pid')", "abre el modelo de ejemplo en la pestaña MODELO"),
                    ("out = sim('lazo_pid', 'StopTime', '10');", "lo simula 10 s"),
                    ("figure; plot(out.tout, out.simout); grid on; xlabel('t (s)')", "señales del primer osciloscopio"),
                    ("set_param('lazo_pid/PID1', 'P', '4')", "cambia la ganancia proporcional del bloque PID1"),
                    ("out2 = sim('lazo_pid', 'StopTime', '10');", "simula otra vez"),
                    ("hold on; plot(out2.tout, out2.simout, '--'); hold off", "comparación en la misma figura"),
                ],
            },
            Example {
                title: "Masa, muelle y amortiguador",
                lines: &[
                    ("m = 1; b = 0.5; k = 4;", "m·x'' + b·x' + k·x = F"),
                    ("A = [0 1; -k/m -b/m]; B = [0; 1/m];", "estados: posición y velocidad"),
                    ("sys = ss(A, B, [1 0], 0);", "salida: la posición"),
                    ("figure; step(sys)", "respuesta a una fuerza de 1 N"),
                    ("[t, x] = ode45(@(t,x) [x(2); (1 - b*x(2) - k*x(1))/m], [0 15], [0; 0]);", "la misma EDO con ode45"),
                    ("figure; plot(t, x(:,1), t, x(:,2)); legend('posición', 'velocidad'); grid on", "los dos estados"),
                ],
            },
        ],
    },
    Subject {
        name: "Sistemas robotizados",
        about: "Transformaciones, Denavit-Hartenberg, cinemática directa e inversa y trayectorias.",
        examples: &[
            Example {
                title: "Matrices de transformación",
                lines: &[
                    ("rotz(90, 'deg')", "gira 90° alrededor de z"),
                    ("transl(1, 2, 3)", "se desplaza (1, 2, 3) sin girar"),
                    ("T = transl(1, 0, 0)*trotz(pi/2)", "primero traslada, luego gira"),
                    ("inv(T)", "transformación inversa"),
                    ("tr2rpy(T, 'deg')", "ángulos roll-pitch-yaw"),
                    ("figure; trplot(T, 'frame', 'B')", "dibuja el sistema de referencia"),
                ],
            },
            Example {
                title: "Robot plano 2R",
                lines: &[
                    ("L(1) = Link([0 0 1 0]);", "[θ d a α]: rotación, eslabón de 1 m"),
                    ("L(2) = Link([0 0 1 0]);", "segunda articulación"),
                    ("r = SerialLink(L, 'name', '2R')", "une las dos articulaciones"),
                    ("T = r.fkine([0 pi/2])", "directa: q1 = 0°, q2 = 90°"),
                    ("q = r.ikine(T, 'q0', [0 1], 'mask', [1 1 0 0 0 0])", "inversa: solo x e y"),
                    ("J = r.jacob0([0 pi/2])", "jacobiana"),
                    ("r.maniplty([0 pi/2])", "manipulabilidad (0 en una singularidad)"),
                    ("qt = jtraj([0 0], [pi/2 pi/4], 50);", "50 posiciones suaves entre dos poses"),
                    ("figure; r.plot(qt)", "el robot y el camino de su extremo"),
                ],
            },
            Example {
                title: "Robot de 6 ejes y trayectorias",
                lines: &[
                    ("mdl_puma560", "carga el PUMA 560: p560, qz, qr, qn"),
                    ("p560", "su tabla Denavit-Hartenberg"),
                    ("T = p560.fkine(qn)", "pose del extremo en la configuración nominal"),
                    ("q = p560.ikine(T);", "una solución de la inversa"),
                    ("norm(p560.fkine(q) - T)", "comprobación: prácticamente 0"),
                    ("figure; p560.plot(qn)", "dibujo del robot"),
                    ("[s, sd] = lspb(0, 1, 50);", "perfil trapezoidal de velocidad"),
                    ("figure; plot(s); hold on; plot(sd*20); hold off; legend('posición', 'velocidad x20'); grid on", "posición y velocidad"),
                ],
            },
        ],
    },
    Subject {
        name: "Física",
        about: "Cinemática, dinámica, energía, oscilaciones y óptica, con números y gráficas. Para Física I y II.",
        examples: &[
            Example {
                title: "Tiro parabólico",
                lines: &[
                    ("v0 = 20; ang = 45; g = 9.81;", "velocidad inicial, ángulo y gravedad"),
                    ("vx = v0*cosd(ang); vy = v0*sind(ang);", "componentes (cosd/sind trabajan en grados)"),
                    ("tvuelo = 2*vy/g", "tiempo de vuelo"),
                    ("alcance = vx*tvuelo", "alcance horizontal"),
                    ("t = linspace(0, tvuelo, 100); x = vx*t; y = vy*t - 0.5*g*t.^2;", "trayectoria"),
                    ("figure; plot(x, y); grid on; xlabel('x (m)'); ylabel('y (m)'); title('Tiro parabólico')", "la parábola"),
                ],
            },
            Example {
                title: "Energía y choques",
                lines: &[
                    ("m = 2; v = 3; Ec = 0.5*m*v^2", "energía cinética (J)"),
                    ("k = 800; x = 0.05; Ep = 0.5*k*x^2", "energía elástica de un resorte (J)"),
                    ("m1=2; m2=3; u1=4; u2=-1;", "choque elástico 1D"),
                    ("v1 = ((m1-m2)*u1 + 2*m2*u2)/(m1+m2)", "velocidad final del cuerpo 1"),
                    ("v2 = ((m2-m1)*u2 + 2*m1*u1)/(m1+m2)", "velocidad final del cuerpo 2"),
                ],
            },
            Example {
                title: "Oscilador (masa-resorte-amortiguador)",
                lines: &[
                    ("m = 1; k = 20; b = 0.5;", "masa, rigidez y rozamiento"),
                    ("wn = sqrt(k/m), zeta = b/(2*sqrt(k*m))", "frecuencia natural y amortiguamiento"),
                    ("G = tf(1, [m b k])", "m·x'' + b·x' + k·x = F"),
                    ("figure; step(G); grid on; title('Respuesta del oscilador')", "cómo oscila y se detiene"),
                ],
            },
            Example {
                title: "Óptica: lente delgada",
                lines: &[
                    ("f = 0.10; do = 0.30;", "focal 10 cm, objeto a 30 cm"),
                    ("di = 1/(1/f - 1/do)", "posición de la imagen (1/f = 1/do + 1/di)"),
                    ("aumento = -di/do", "aumento lateral (negativo: imagen invertida)"),
                ],
            },
        ],
    },
    Subject {
        name: "Química",
        about: "Gases, disoluciones, pH, estequiometría y cinética. Para Química General.",
        examples: &[
            Example {
                title: "Gases ideales (PV = nRT)",
                lines: &[
                    ("R = 0.082; n = 2; T = 298;", "R en atm·L/(mol·K), 2 mol, 25 °C"),
                    ("V = linspace(1, 20, 100);", "volumen de 1 a 20 L"),
                    ("P = n*R*T ./ V;", "presión en cada volumen"),
                    ("figure; plot(V, P); grid on; xlabel('V (L)'); ylabel('P (atm)'); title('Isoterma')", "ley de Boyle"),
                ],
            },
            Example {
                title: "Disoluciones y pH",
                lines: &[
                    ("n = 0.5; V = 2; M = n/V", "molaridad (mol/L)"),
                    ("pH = -log10(0.01)", "pH de una disolución con [H+] = 0,01 M"),
                    ("H = 10^(-3.5)", "concentración de H+ a partir de pH = 3,5"),
                ],
            },
            Example {
                title: "Estequiometría",
                lines: &[
                    ("masa = 18; Mm = 180.16;", "18 g de glucosa y su masa molar"),
                    ("moles = masa/Mm", "cantidad de sustancia (mol)"),
                    ("NA = 6.022e23; particulas = moles*NA", "número de moléculas"),
                ],
            },
            Example {
                title: "Cinética de primer orden",
                lines: &[
                    ("k = 0.3; C0 = 1;", "constante de velocidad y concentración inicial"),
                    ("t = linspace(0, 15, 100); C = C0*exp(-k*t);", "C(t) = C0·e^(−kt)"),
                    ("thalf = log(2)/k", "tiempo de vida media"),
                    ("figure; plot(t, C); grid on; xlabel('t'); ylabel('C'); title('Decaimiento')", "la curva"),
                ],
            },
        ],
    },
    Subject {
        name: "Mecánica y resistencia",
        about: "Tensión y deformación, vigas, tensiones principales y mecanismos. Para Resistencia de materiales y Mecánica de máquinas.",
        examples: &[
            Example {
                title: "Tensión y deformación (Hooke)",
                lines: &[
                    ("F = 10000; A = 2e-4;", "fuerza 10 kN, sección 2 cm²"),
                    ("sigma = F/A", "tensión (Pa)"),
                    ("E = 210e9; eps = sigma/E", "deformación unitaria (acero)"),
                    ("L = 1.5; dL = eps*L", "alargamiento de una barra de 1,5 m"),
                ],
            },
            Example {
                title: "Viga biapoyada con carga puntual",
                lines: &[
                    ("L = 4; P = 2000; a = 1.5; b = L - a;", "carga P a distancia a de un apoyo"),
                    ("RA = P*b/L, RB = P*a/L", "reacciones en los apoyos"),
                    ("Mmax = RA*a", "momento flector máximo (bajo la carga)"),
                ],
            },
            Example {
                title: "Tensiones principales y Von Mises",
                lines: &[
                    ("sx = 120; sy = 40; txy = 30;", "estado plano de tensiones (MPa)"),
                    ("c = (sx+sy)/2; rad = sqrt(((sx-sy)/2)^2 + txy^2);", "centro y radio del círculo de Mohr"),
                    ("s1 = c + rad, s2 = c - rad", "tensiones principales"),
                    ("vm = sqrt(s1^2 - s1*s2 + s2^2)", "tensión equivalente de Von Mises"),
                ],
            },
            Example {
                title: "Mecanismo: manivela",
                lines: &[
                    ("w = 100; r = 0.05; v = w*r", "velocidad del extremo (m/s)"),
                    ("th = linspace(0, 2*pi, 200); x = r*cos(th); y = r*sin(th);", "trayectoria del punto"),
                    ("figure; plot(x, y); grid on; title('Trayectoria de la manivela')", "circunferencia"),
                ],
            },
        ],
    },
    Subject {
        name: "Termodinámica y fluidos",
        about: "Trabajo y rendimiento, Bernoulli y Reynolds, y conducción del calor. Para Termodinámica, Mecánica de fluidos y Transmisión del calor.",
        examples: &[
            Example {
                title: "Trabajo y rendimiento de Carnot",
                lines: &[
                    ("n=1; R=8.314; T=350; V1=0.01; V2=0.03;", "expansión isoterma de 1 mol"),
                    ("W = n*R*T*log(V2/V1)", "trabajo (J)"),
                    ("Tc = 300; Th = 500; eta = 1 - Tc/Th", "rendimiento máximo entre dos focos"),
                ],
            },
            Example {
                title: "Fluidos: Reynolds y Bernoulli",
                lines: &[
                    ("rho = 1000; v = 2; D = 0.05; mu = 1e-3;", "agua a 2 m/s por un tubo de 5 cm"),
                    ("Re = rho*v*D/mu", "número de Reynolds (>2300 ya no es laminar)"),
                    ("P1 = 2e5; z1 = 0; z2 = 3; g = 9.81;", "Bernoulli entre dos puntos"),
                    ("P2 = P1 - 0.5*rho*v^2 + rho*g*(z1 - z2)", "presión en el punto de arriba"),
                ],
            },
            Example {
                title: "Conducción en una pared",
                lines: &[
                    ("k = 0.8; A = 10; e = 0.2; dT = 20;", "k, área, espesor y salto de temperatura"),
                    ("Q = k*A*dT/e", "flujo de calor (W)"),
                    ("x = linspace(0, e, 50); T = 25 - (dT/e)*x;", "perfil de temperatura"),
                    ("figure; plot(x*100, T); grid on; xlabel('x (cm)'); ylabel('T (°C)'); title('Pared')", "recta de temperatura"),
                ],
            },
        ],
    },
    Subject {
        name: "Electrotecnia y máquinas",
        about: "Potencia en alterna, fasores, sistemas trifásicos y ensayos del transformador. Para Electrotecnia.",
        examples: &[
            Example {
                title: "Potencia en alterna",
                lines: &[
                    ("V = 230; I = 10; fi = 30;", "tensión, corriente y desfase (grados)"),
                    ("P = V*I*cosd(fi)", "potencia activa (W)"),
                    ("Q = V*I*sind(fi)", "potencia reactiva (VAr)"),
                    ("S = V*I", "potencia aparente (VA)"),
                    ("fp = cosd(fi)", "factor de potencia"),
                ],
            },
            Example {
                title: "Fasores (números complejos)",
                lines: &[
                    ("Z = 3 + 4i", "impedancia R + jX"),
                    ("abs(Z), angle(Z)*180/pi", "módulo y fase (grados)"),
                    ("V = 230; I = V/Z", "corriente fasorial"),
                    ("abs(I), angle(I)*180/pi", "módulo y fase de la corriente"),
                ],
            },
            Example {
                title: "Sistema trifásico equilibrado",
                lines: &[
                    ("Vl = 400; Vf = Vl/sqrt(3)", "tensión de línea y de fase (estrella)"),
                    ("Il = 15; fi = 25;", "corriente de línea y desfase"),
                    ("P = sqrt(3)*Vl*Il*cosd(fi)", "potencia activa trifásica (W)"),
                ],
            },
            Example {
                title: "Transformador: ensayos",
                lines: &[
                    ("V1=230; V2=24; rt = V1/V2", "relación de transformación"),
                    ("Pcu=120; In=10; Rcc=Pcu/In^2", "cortocircuito: resistencia equivalente"),
                    ("Pfe=60; V0=230; I0=0.5; cosf0=Pfe/(V0*I0)", "vacío: factor de potencia"),
                ],
            },
        ],
    },
    Subject {
        name: "Transmisión del calor",
        about: "Conducción, convección y radiación, resistencias térmicas e intercambiadores. Para Transmisión del calor.",
        examples: &[
            Example {
                title: "Los tres modos",
                lines: &[
                    ("k=50; A=2; e=0.01; dT=100; Qcond=k*A*dT/e", "conducción por una placa (W)"),
                    ("h=25; Qconv=h*A*dT", "convección (W)"),
                    ("sigma=5.67e-8; eps=0.9; T1=400; T2=300; Qrad=eps*sigma*A*(T1^4-T2^4)", "radiación (W)"),
                ],
            },
            Example {
                title: "Resistencias térmicas en serie",
                lines: &[
                    ("k=0.8; A=5; e=0.2; h=15; dT=30;", "pared con convección fuera"),
                    ("Rcond=e/(k*A), Rconv=1/(h*A)", "resistencias de conducción y convección"),
                    ("Rtot=Rcond+Rconv; Q=dT/Rtot", "flujo de calor total (W)"),
                ],
            },
            Example {
                title: "Intercambiador (LMTD)",
                lines: &[
                    ("dT1=60; dT2=20;", "saltos de temperatura en los extremos"),
                    ("LMTD=(dT1-dT2)/log(dT1/dT2)", "diferencia media logarítmica"),
                    ("U=500; A=3; Q=U*A*LMTD", "calor intercambiado (W)"),
                ],
            },
        ],
    },
    Subject {
        name: "Informática aplicada",
        about: "Vectores, bucles, condiciones, ordenación y matrices como tablas. Para Informática aplicada.",
        examples: &[
            Example {
                title: "Vectores y bucles",
                lines: &[
                    ("v = 3:2:15", "vector de impares"),
                    ("s = 0; for x = v, s = s + x; end, s", "suma con un bucle"),
                    ("sum(v), mean(v), max(v)", "lo mismo con funciones"),
                ],
            },
            Example {
                title: "Condiciones y funciones",
                lines: &[
                    ("f = @(n) mod(n,2)==0;", "¿es par?"),
                    ("arrayfun(f, 1:6)", "aplica a 1..6: 0/1"),
                    ("factorial(5), nchoosek(5,2)", "factorial y número combinatorio"),
                ],
            },
            Example {
                title: "Ordenar y buscar",
                lines: &[
                    ("x = [5 2 9 1 7];", "datos"),
                    ("[xs, idx] = sort(x)", "ordenados y sus posiciones"),
                    ("find(x > 4)", "posiciones de los mayores que 4"),
                    ("ismember(9, x)", "¿está el 9?"),
                ],
            },
            Example {
                title: "Matrices como tablas",
                lines: &[
                    ("M = magic(4)", "cuadrado mágico 4x4"),
                    ("sum(M), sum(M,2)", "suma por columnas y por filas"),
                    ("M(2,:), M(:,3)", "una fila y una columna"),
                ],
            },
        ],
    },
    Subject {
        name: "Expresión gráfica",
        about: "Cálculo de ajustes ISO (juegos y aprietes entre agujero y eje). Para Expresión gráfica.",
        examples: &[Example {
            title: "Ajuste agujero-eje",
            lines: &[
                ("D = 50;", "diámetro nominal (mm)"),
                ("Es = 0.025; Ei = 0;", "desviaciones del agujero (sup., inf.)"),
                ("es = -0.025; ei = -0.050;", "desviaciones del eje (sup., inf.)"),
                ("Jmax = Es - ei", "juego máximo"),
                ("Jmin = Ei - es", "juego mínimo (negativo = aprieto)"),
                ("IT_agujero = Es - Ei, IT_eje = es - ei", "tolerancias"),
            ],
        }],
    },
    Subject {
        name: "Instrumentación y señales",
        about: "Escalado de variables y señales de proceso (temperatura, caudal, presión): 4-20 mA, porcentaje de span y lazos de control. Para Instrumentación, Automatización y Regulación.",
        examples: &[
            Example {
                title: "Sensor de temperatura (4-20 mA)",
                lines: &[
                    ("T = 65; Tmin = 0; Tmax = 100;", "sensor de 0 a 100 °C, lectura 65 °C"),
                    ("i = eng2ma(T, Tmin, Tmax)", "corriente que da el transmisor (mA)"),
                    ("pc = eng2pc(T, Tmin, Tmax)", "porcentaje de span (%)"),
                    ("Tr = ma2eng(12, Tmin, Tmax)", "12 mA equivalen a… (media escala)"),
                ],
            },
            Example {
                title: "Transmisor de caudal",
                lines: &[
                    ("q = [0 50 100 150 200]; qmin = 0; qmax = 200;", "lecturas de caudal (m³/h)"),
                    ("ima = eng2ma(q, qmin, qmax)", "corriente de cada lectura"),
                    ("figure; plot(q, ima); grid on; xlabel('m^3/h'); ylabel('mA'); title('Transmisor de caudal')", "recta 4-20 mA"),
                ],
            },
            Example {
                title: "Escalado genérico y normalizar",
                lines: &[
                    ("v = [12 15 18 21];", "una variable de proceso"),
                    ("u = scale(v, 10, 25, 0, 100)", "la paso a 0-100 % entre 10 y 25"),
                    ("rescale(v)", "normaliza min…max a 0…1"),
                ],
            },
            Example {
                title: "Lazo de control de temperatura",
                lines: &[
                    ("SP = 70; PV = 64; e = SP - PV", "setpoint, variable de proceso y error (°C)"),
                    ("Gp = tf(1, [50 1]);", "proceso térmico de primer orden (τ = 50 s)"),
                    ("Kp = 5; Lazo = feedback(Kp*Gp, 1);", "lazo cerrado con control proporcional"),
                    ("figure; step(70*Lazo); grid on; title('Alcanzando el setpoint')", "cómo llega a 70 °C"),
                ],
            },
            Example {
                title: "Termopar y Pt100",
                lines: &[
                    ("tc2mv(250, 'K')", "emf de un termopar tipo K a 250 °C (mV)"),
                    ("mv2tc(10.16, 'K')", "°C que corresponden a 10,16 mV"),
                    ("pt100(80)", "resistencia de una Pt100 a 80 °C (Ω)"),
                    ("pt100inv(119.4)", "°C que mide una Pt100 de 119,4 Ω"),
                ],
            },
            Example {
                title: "Caudal por placa orificio",
                lines: &[
                    ("pc = 0:10:100;", "señal del transmisor de ΔP (%)"),
                    ("Q = dpflow(pc, 300);", "caudal real (qmax = 300 m³/h)"),
                    (
                        "figure; plot(pc, Q); grid on; xlabel('% senal'); ylabel('m^3/h'); title('Extraccion de raiz')",
                        "curva no lineal (raíz cuadrada)",
                    ),
                    ("dpflow_pc(150, 300)", "qué % da un caudal de 150 m³/h (= 25 %)"),
                ],
            },
        ],
    },
    Subject {
        name: "Sintonía de PID",
        about: "Reglas clásicas para ajustar un PID: Ziegler–Nichols (lazo abierto y cerrado), Cohen–Coon y lambda/IMC. Para Regulación automática y Control por computador.",
        examples: &[
            Example {
                title: "Ziegler–Nichols en lazo cerrado",
                lines: &[
                    ("Ku = 8; Pu = 2.5;", "ganancia y periodo últimos (del ensayo)"),
                    ("s = znclosed(Ku, Pu, 'PID')", "parámetros del PID"),
                    ("Kp = s.Kp, Ti = s.Ti, Td = s.Td", "léelos por separado"),
                ],
            },
            Example {
                title: "A partir de la curva de reacción (FOPDT)",
                lines: &[
                    ("K = 2; L = 0.5; T = 4;", "ganancia, retardo y constante del proceso"),
                    ("zn = znopen(K, L, T, 'PID')", "Ziegler–Nichols en lazo abierto"),
                    ("cc = cohencoon(K, L, T, 'PID')", "Cohen–Coon (suele quedar más fino)"),
                ],
            },
            Example {
                title: "Simular el lazo con el PID sintonizado",
                lines: &[
                    ("K=2; L=0.5; T=4; Gp = tf(K, [T 1]);", "proceso de primer orden"),
                    ("s = znclosed(8, 2.5, 'PID'); C = pid(s.Kp, s.Ki, s.Kd);", "PID de Ziegler–Nichols"),
                    ("Lazo = feedback(C*Gp, 1);", "lazo cerrado"),
                    ("figure; step(Lazo); grid on; title('Respuesta con PID (ZN)')", "cómo responde"),
                ],
            },
            Example {
                title: "Sintonía lambda (más suave)",
                lines: &[
                    ("K=2; L=0.5; T=4;", "proceso FOPDT"),
                    ("lam = lambdatune(K, L, T, 3)", "lambda = 3 s: respuesta suave"),
                    ("Kp = lam.Kp, Ti = lam.Ti", "el PI resultante"),
                ],
            },
        ],
    },
    Subject {
        name: "Señales y Fourier",
        about: "Espectro de una señal, FFT/IFFT, ondas y pulsos, fase y suavizado. Útil en Matemáticas III, circuitos en alterna, electrónica y regulación.",
        examples: &[
            Example {
                title: "Transformada de Fourier (FFT)",
                lines: &[
                    ("fs = 100; t = 0:1/fs:1-1/fs;", "1 s muestreado a 100 Hz"),
                    ("x = sin(2*pi*5*t) + 0.5*sin(2*pi*12*t);", "suma de 5 Hz y 12 Hz"),
                    ("X = fft(x);", "espectro (números complejos)"),
                    ("N = length(x); mag = abs(X)/N;", "amplitud normalizada"),
                    ("fr = (0:N-1)*fs/N;", "eje de frecuencias en Hz"),
                    ("figure; stem(fr(1:N/2), 2*mag(1:N/2)); xlabel('Hz'); ylabel('amplitud'); grid on", "picos en 5 y 12 Hz"),
                ],
            },
            Example {
                title: "Reconstruir la señal (IFFT) y fase",
                lines: &[
                    ("fs = 100; t = 0:1/fs:1-1/fs; x = sin(2*pi*5*t);", "una señal"),
                    ("X = fft(x);", "al dominio de la frecuencia"),
                    ("xr = ifft(X);", "y de vuelta al tiempo"),
                    ("max(abs(xr - x))", "diferencia ~ 0: es la misma señal"),
                    ("ph = unwrap(angle(X));", "fase continua, sin saltos de 2π"),
                ],
            },
            Example {
                title: "Ondas y pulsos",
                lines: &[
                    ("t = linspace(0, 4*pi, 400);", "cuatro periodos"),
                    ("figure; plot(t, sawtooth(t)); grid on; title('Diente de sierra')", "onda de −1 a 1"),
                    ("tt = linspace(-3, 3, 400);", "eje centrado en 0"),
                    ("figure; plot(tt, rectpuls(tt,2), tt, tripuls(tt,2), tt, sinc(tt))", "pulso rectangular, triangular y sinc"),
                    ("legend('rect','tri','sinc'); grid on", "leyenda"),
                ],
            },
            Example {
                title: "Suavizado con media móvil",
                lines: &[
                    ("t = linspace(0,1,200); x = sin(2*pi*3*t) + 0.4*randn(1,200);", "señal con ruido"),
                    ("y = movmean(x, 11);", "media móvil de 11 muestras"),
                    ("figure; plot(t, x, t, y); legend('ruidosa','suavizada'); grid on", "el ruido se atenúa"),
                ],
            },
        ],
    },
    Subject {
        name: "Electrónica y digital",
        about: "Sistemas de numeración, operaciones bit a bit, lógica y transitorios RC. Para Informática, Electrónica digital, Fundamentos de electrónica y Sistemas con microprocesador.",
        examples: &[
            Example {
                title: "Bases y operaciones de bits",
                lines: &[
                    ("dec2bin(201)", "201 en binario"),
                    ("bin2dec('11001001')", "y de vuelta a 201"),
                    ("dec2hex(255), hex2dec('FF')", "255 ↔ FF en hexadecimal"),
                    ("bitand(12,10), bitor(12,10), bitxor(12,10)", "AND, OR y XOR bit a bit"),
                    ("bitshift(1,4), bitshift(240,-4)", "desplazar bits: ×16 y ÷16"),
                ],
            },
            Example {
                title: "Tabla de verdad (XOR)",
                lines: &[("for a=0:1, for b=0:1, fprintf('%d XOR %d = %d\\n', a, b, bitxor(a,b)); end, end", "las 4 combinaciones")],
            },
            Example {
                title: "Transitorio de un circuito RC",
                lines: &[
                    ("R = 1e3; C = 1e-6;", "R = 1 kΩ, C = 1 µF"),
                    ("G = tf(1, [R*C 1])", "filtro paso bajo RC"),
                    ("tau = R*C", "constante de tiempo (s)"),
                    ("figure; step(G); grid on; title('Carga del condensador')", "respuesta al escalón"),
                    ("figure; bode(G); grid on", "gana poco a alta frecuencia"),
                ],
            },
        ],
    },
    Subject {
        name: "Pruebas",
        about: "Comprobación de la app: ejecuta cada prueba y mira si sale lo que dice cada línea. Si algo falla, apunta el número de la prueba y el comando.",
        examples: &[
            Example {
                title: "Prueba 1: cálculo y matrices",
                lines: &[
                    ("x = 2 + 3*4", "debe salir 14"),
                    ("A = [4 -2; 1 1];", "matriz 2x2"),
                    ("d = det(A)", "debe salir 6"),
                    ("v = eig(A)'", "debe salir 2 y 3, en cualquier orden"),
                    ("x = A\\[2; 3]", "debe salir 1.3333 y 1.6667"),
                    ("r = roots([1 -6 11 -6])'", "debe salir 1, 2 y 3, en cualquier orden"),
                    ("s = 0; for k = 1:100, s = s + k; end, s", "debe salir 5050"),
                ],
            },
            Example {
                title: "Prueba 2: gráficas",
                lines: &[
                    ("t = 0:0.01:2;", "tiempo"),
                    (
                        "figure; plot(t, sin(2*pi*t), t, cos(2*pi*t)); grid on; legend('seno', 'coseno'); xlabel('t (s)'); title('Prueba 2')",
                        "dos curvas con leyenda, rejilla y título",
                    ),
                    ("figure; subplot(2,1,1); stem(0:10, (0:10).^2); subplot(2,1,2); bar([3 1 4 1 5])", "dos gráficas apiladas: palitos y barras"),
                    ("[X, Y] = meshgrid(-2:0.2:2); figure; surf(X, Y, X.*exp(-X.^2 - Y.^2))", "superficie en 3D"),
                ],
            },
            Example {
                title: "Prueba 3: funciones de transferencia",
                lines: &[
                    ("s = tf('s'); G = 10/(s^2 + 2*s + 10)", "función de transferencia de 2.º orden"),
                    ("p = pole(G)'", "debe salir -1 ± 3i"),
                    ("k = dcgain(G)", "debe salir 1"),
                    ("[wn, zeta] = damp(G); [wn(1) zeta(1)]", "debe salir 3.1623 y 0.3162"),
                    ("S = stepinfo(G); Mp = S.Overshoot", "sobreoscilación: unos 35 %"),
                    ("T = feedback(5*G, 1); kT = dcgain(T)", "lazo cerrado: debe salir 0.8333"),
                ],
            },
            Example {
                title: "Prueba 4: respuestas en el tiempo",
                lines: &[
                    ("G = tf(10, [1 2 10]);", "planta"),
                    ("figure; step(G); grid on", "escalón: sube, pasa de 1 y se asienta en 1"),
                    ("figure; impulse(G)", "impulso: oscila y se apaga"),
                    ("t = 0:0.01:5; figure; lsim(G, sin(2*t), t)", "respuesta a un seno"),
                ],
            },
            Example {
                title: "Prueba 5: Bode, Nyquist y lugar de las raíces",
                lines: &[
                    ("G = tf(4, [1 2 0]);", "planta con integrador"),
                    ("figure; bode(G); grid on", "módulo y fase"),
                    ("figure; bodeasin(G)", "el mismo Bode con las rectas que se dibujan a mano"),
                    ("[Gm, Pm, Wcg, Wcp] = margin(G); [Pm Wcp]", "debe salir 51.83 grados y 1.5723 rad/s"),
                    ("figure; margin(G)", "Bode con los márgenes marcados"),
                    ("figure; nyquist(G)", "diagrama de Nyquist"),
                    ("figure; rlocus(G); sgrid(0.5, 2)", "lugar de las raíces con rejilla"),
                    ("routh([1 2 3 4 5])", "tabla de Routh: dos cambios de signo"),
                ],
            },
            Example {
                title: "Prueba 6: redes de adelanto y atraso",
                lines: &[
                    ("s = tf('s'); G = 4/(s*(s + 2));", "planta"),
                    ("C1 = adelanto(G, 50, 10)", "escribe 7 pasos; margen final cerca de 50 grados"),
                    ("C2 = atraso(G, 50, 10)", "escribe 7 pasos; margen final cerca de 50 grados"),
                    ("C3 = adelanto_ldr(G, 0.5, 4)", "cero en -2.93, polo en -5.46, Kc = 4.73"),
                    ("p = pole(feedback(C3*G, 1))'", "debe incluir -2 ± 3.4641i"),
                    (
                        "figure; step(feedback(C1*G, 1), feedback(C2*G, 1), 6); legend('adelanto', 'atraso')",
                        "dos escalones: el de adelanto es el rápido",
                    ),
                ],
            },
            Example {
                title: "Prueba 7: PID y conexión por nombres",
                lines: &[
                    ("G = tf(4, [1 2 0]); G.InputName = 'u'; G.OutputName = 'y';", "planta: de u a y"),
                    ("C = pid(2, 1); C.InputName = 'e'; C.OutputName = 'u';", "PI: de e a u"),
                    ("S = sumblk('e = r - y');", "sumador"),
                    ("T = connect(G, C, S, 'r', 'y'); tf(T)", "debe salir (8 s + 4)/(s^3 + 2 s^2 + 8 s + 4)"),
                    ("Cpi = pidtune(tf(1, [1 3 2]), 'PI')", "un PI con aviso de regla propia"),
                ],
            },
            Example {
                title: "Prueba 8: control digital",
                lines: &[
                    ("G = tf(1, [1 1]); Ts = 0.1;", "planta y periodo"),
                    ("Gz = c2d(G, Ts, 'zoh')", "debe salir 0.09516/(z - 0.9048)"),
                    ("pz = pole(Gz)", "debe salir 0.9048"),
                    ("figure; step(Gz, 3)", "escalón en escalera"),
                    ("y = filter(1, [1 -0.5], [1 0 0 0])", "debe salir 1, 0.5, 0.25, 0.125"),
                    ("jury([1 -1.2 0.5])", "tabla de Jury: estable"),
                ],
            },
            Example {
                title: "Prueba 9: simbólico",
                lines: &[
                    ("syms x t s a", "símbolos"),
                    ("d = diff(x^3*sin(x), x)", "derivada: 3*x^2*sin(x) + x^3*cos(x)"),
                    ("I = int(x^2, x, 0, 3)", "debe salir 9"),
                    ("F = laplace(exp(-a*t))", "debe salir 1/(s + a)"),
                    ("f = ilaplace(1/(s^2 + 4))", "debe salir 1/2*sin(2*t)"),
                    ("r = solve(x^2 - 5*x + 6 == 0, x)", "debe salir 2 y 3, en cualquier orden"),
                    ("syms y(t); sol = dsolve(diff(y, t) == -2*y, y(0) == 1)", "debe salir exp(-2*t)"),
                ],
            },
            Example {
                title: "Prueba 10: estadística",
                lines: &[
                    ("d = [4 8 15 16 23 42];", "datos"),
                    ("[mean(d) median(d) std(d)]", "debe salir 18, 15.5 y 13.4907"),
                    ("p = normcdf(1.96)", "debe salir 0.9750"),
                    ("tc = tinv(0.975, 9)", "debe salir 2.2622"),
                    ("b = binopdf(3, 10, 0.2)", "debe salir 0.2013"),
                    ("c = polyfit([1 2 3 4], [2.1 3.9 6.2 7.8], 1)", "recta: pendiente 1.94, corte 0.15"),
                    ("figure; hist(randn(1, 500), 15)", "histograma con forma de campana"),
                ],
            },
            Example {
                title: "Prueba 11: robótica",
                lines: &[
                    ("R = rotz(pi/2)", "giro de 90 grados: primera fila 0 -1 0"),
                    ("T = transl(1, 2, 3)*trotx(pi)", "matriz 4x4 con 1, 2, 3 en la última columna"),
                    ("L(1) = Link([0 0 1 0]); L(2) = Link([0 0 1 0]); r = SerialLink(L, 'name', 'dos barras')", "robot plano de 2 articulaciones"),
                    ("T = r.fkine([0 pi/2])", "posición de la punta: x = 1, y = 1"),
                    ("J = r.jacob0([0 pi/2])", "jacobiano 6x2"),
                    ("q = jtraj([0 0], [pi/2 pi/4], 20); figure; plot(q)", "dos curvas suaves de trayectoria"),
                    ("figure; r.plot([0 pi/2])", "dibujo del robot en L"),
                ],
            },
            Example {
                title: "Prueba 12: archivos y modelo de bloques",
                lines: &[
                    ("a = 7; M = magic(3);", "datos"),
                    ("save prueba_datos a M", "guarda en la carpeta JeraMath de la app"),
                    ("clear; load prueba_datos; a", "tras borrar y cargar debe salir 7"),
                    ("csvwrite('prueba_tabla.csv', M); N = csvread('prueba_tabla.csv')", "debe salir la misma matriz mágica: 8 1 6 / 3 5 7 / 4 9 2"),
                    (
                        "out = sim('lazo_pid', 'StopTime', '5'); figure; plot(out.tout, out.simout); grid on",
                        "simula el modelo de ejemplo y dibuja su salida",
                    ),
                    ("n = input('Escribe un número: '); doble = 2*n", "abre un diálogo; debe salir el doble de lo que escribas"),
                ],
            },
        ],
    },
];

impl Example {
    /// The example as a script: each command with its comment.
    pub(crate) fn script(&self) -> String {
        let mut out = format!("% {}\n", self.title);
        for (cmd, note) in self.lines {
            out.push_str(&format!("{cmd:<44} % {note}\n"));
        }
        out
    }
}

/// The section: subjects, the examples of the chosen one, and the chosen example as a session.
pub(crate) fn ui(ui: &mut egui::Ui, subject: &mut usize, example: &mut usize) -> Option<Action> {
    let pal = theme::palette(false);
    let mut action = None;
    ui.horizontal(|ui| {
        ui.heading("Ayuda y ejemplos");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::wide(ui, Icon::Close, "Cerrar", false).clicked() {
                action = Some(Action::Close);
            }
        });
    });
    ui.label(
        RichText::new("Elige una asignatura y un ejemplo. «Ejecutar» escribe cada comando en la ventana de comandos, como lo harías tú.")
            .small()
            .color(pal.text_dim),
    );
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for (k, s) in SUBJECTS.iter().enumerate() {
            let on = *subject == k;
            let text = RichText::new(s.name).size(12.5).color(if on { Color32::WHITE } else { pal.text });
            if ui.add(egui::Button::new(text).fill(if on { pal.accent } else { pal.chrome })).clicked() {
                *subject = k;
                *example = 0;
            }
        }
    });
    let s = &SUBJECTS[(*subject).min(SUBJECTS.len() - 1)];
    ui.add_space(4.0);
    ui.label(RichText::new(s.about).color(pal.text));
    ui.horizontal_wrapped(|ui| {
        for (k, e) in s.examples.iter().enumerate() {
            if ui.selectable_label(*example == k, e.title).clicked() {
                *example = k;
            }
        }
    });
    let programs = programs_of(s);
    if !programs.is_empty() {
        ui.label(RichText::new("Programas completos (piden los datos al ejecutarse):").small().color(pal.text_dim));
        ui.horizontal_wrapped(|ui| {
            for (k, p) in programs.iter().enumerate() {
                if ui.selectable_label(*example == s.examples.len() + k, format!("{}.m", p.name)).clicked() {
                    *example = s.examples.len() + k;
                }
            }
        });
    }
    if let Some(p) = example.checked_sub(s.examples.len()).and_then(|k| programs.get(k)) {
        ui.add_space(4.0);
        ui.label(RichText::new(p.about).color(pal.text));
        egui::Frame::new()
            .fill(crate::theme::palette(false).panel)
            .stroke(egui::Stroke::new(1.0, pal.header))
            .corner_radius(4.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::both()
                    .id_salt("program")
                    .max_height((ui.ctx().content_rect().height() * 0.36).max(120.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let font = egui::TextStyle::Monospace.resolve(ui.style());
                        ui.add(egui::Label::new(crate::editor::job(p.source, &font)).wrap_mode(egui::TextWrapMode::Extend).selectable(true));
                    });
            });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if icons::wide(ui, Icon::Run, "Ejecutar", false).clicked() {
                action = Some(Action::Run);
            }
            if icons::wide(ui, Icon::Editor, "Abrir en el editor", false).clicked() {
                action = Some(Action::Edit);
            }
        });
        return action;
    }
    let e = &s.examples[(*example).min(s.examples.len() - 1)];
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(crate::theme::palette(false).panel)
        .stroke(egui::Stroke::new(1.0, pal.header))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::both()
                .id_salt("example")
                .max_height((ui.ctx().content_rect().height() * 0.42).max(140.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let font = egui::TextStyle::Monospace.resolve(ui.style());
                    for (cmd, note) in e.lines {
                        let mut job = crate::editor::job(&format!(">> {cmd}"), &font);
                        job.append(
                            &format!("    % {note}"),
                            0.0,
                            egui::TextFormat { font_id: font.clone(), color: pal.comment, ..Default::default() },
                        );
                        ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend).selectable(true));
                    }
                });
        });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if icons::wide(ui, Icon::Run, "Ejecutar en la ventana de comandos", false).clicked() {
            action = Some(Action::Run);
        }
        if icons::wide(ui, Icon::Editor, "Abrir como script en el editor", false).clicked() {
            action = Some(Action::Edit);
        }
    });
    ui.label(RichText::new("También desde la ventana de comandos: escribe  ejemplos  o  demo.").small().color(pal.text_dim));
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use jeralab_engine::mlang::Interp;

    #[test]
    fn every_example_runs_from_a_clean_workspace() {
        for s in SUBJECTS {
            for e in s.examples {
                let mut it = Interp::new();
                // What the app gives every session: a folder for files and, when a command
                // asks for input, an answer.
                let dir = std::env::temp_dir().join(format!("jeralab-examples-{}", std::process::id()));
                std::fs::create_dir_all(&dir).unwrap();
                it.data_dir = Some(dir);
                for (cmd, _) in e.lines {
                    if cmd.contains("input(") {
                        it.input_answers.push_back("4".into());
                    }
                    if let Err(err) = it.run(cmd) {
                        panic!("{} / {}: `{cmd}` fails: {err}", s.name, e.title);
                    }
                    it.take_output();
                }
            }
        }
    }

    #[test]
    fn the_robot_programs_run_with_answers() {
        let answers: &[(&str, &[&str])] = &[
            ("tcts", &["2", "2", "3", "4", "60"]),
            ("Calculo_angulos_eslabones", &["1", "1", "1", "1"]),
            ("calc_jaco", &["2", "2", "2*c1+c12", "2*s1+s12", "s", "g", "30", "45"]),
            ("R_T_V3", &["R(z,t1)*T(x,l1)*R(z,t2)*T(x,l2)"]),
            ("EvalAngle_R_T_V3", &["R(z,t1)*T(x,l1)*R(z,t2)*T(x,l2)", "s", "1", "1", "1", "30", "45"]),
            ("Interpolador_cubico_o_lineal", &["2", "1", "0", "0", "0", "10", "2", "0"]),
            ("Interpolador_cubico_o_lineal_comprobador", &["2", "1", "0", "0", "0", "10", "2", "0", "1", "fin"]),
            ("interpolador_graficado", &["1", "1", "2", "1", "0", "0", "90", "0", "2"]),
            ("interpolador_graficado_no_confirm", &["1", "1", "2", "2", "0", "0", "90", "0", "2", "1", "fin"]),
            ("interpolador_graficado_2_3eslab", &["2", "1", "1", "2", "1", "0", "0", "90", "0", "2", "1", "fin"]),
            ("calculateForwardKinematics", &["2", "1", "1", "2", "1", "0", "0", "90", "0", "2", "1", "fin"]),
            ("dibujo_pos", &["1", "1", "30", "45"]),
        ];
        assert_eq!(answers.len(), ROBOT_PROGRAMS.len());
        let mut out = std::collections::HashMap::new();
        for p in ROBOT_PROGRAMS {
            let given = answers.iter().find(|(n, _)| *n == p.name).unwrap_or_else(|| panic!("no answers for {}", p.name)).1;
            let mut it = Interp::new();
            it.input_answers = given.iter().map(ToString::to_string).collect();
            if let Err(e) = it.run(p.source) {
                panic!("{}: {e}", p.name);
            }
            assert!(it.input_answers.is_empty(), "{}: it asked for less than expected", p.name);
            out.insert(p.name, (it.take_output(), it.figures.len()));
        }
        // What they work out, against the same by hand.
        assert!(out["tcts"].0.contains("3.6056"));
        assert!(out["Calculo_angulos_eslabones"].0.contains("Tita2 = 90.00"));
        assert!(out["calc_jaco"].0.contains("-2*s1 - s12") && out["calc_jaco"].0.contains("-1.9659"));
        assert!(out["R_T_V3"].0.contains("c12*l2 + c1*l1") && out["R_T_V3"].0.contains("-s12"));
        assert!(out["EvalAngle_R_T_V3"].0.contains("0.258819") && out["EvalAngle_R_T_V3"].0.contains("1.465926"));
        assert!(out["Interpolador_cubico_o_lineal_comprobador"].0.contains("dq(t)  = 7.5000"));
        for name in ["interpolador_graficado", "interpolador_graficado_no_confirm", "interpolador_graficado_2_3eslab", "calculateForwardKinematics"] {
            assert_eq!(out[name].1, 2, "{name}: the arm and the three curves");
        }
        // dibujo_pos draws the arm once (nested functions sharing L1, L2 and the sliders' values).
        assert_eq!(out["dibujo_pos"].1, 1, "dibujo_pos: the drawing of the arm");
    }

    #[test]
    fn dibujo_pos_sliders_move_the_arm() {
        let src = ROBOT_PROGRAMS.iter().find(|p| p.name == "dibujo_pos").unwrap().source;
        let mut it = Interp::new();
        it.input_answers = ["1", "1", "30", "45"].iter().map(ToString::to_string).collect();
        it.run(src).unwrap();
        // The sliders for the two angles, with their callback, and a live workspace behind them.
        let sliders: Vec<usize> = it.controls.iter().enumerate().filter(|(_, c)| c.style == "slider").map(|(i, _)| i).collect();
        assert_eq!(sliders.len(), 2);
        assert!(it.controls[sliders[0]].callback.is_some() && it.live_scope.is_some());
        let drawing = |it: &Interp| -> Vec<(u64, u64)> {
            it.figures[0]
                .axes
                .iter()
                .flat_map(|(_, a)| a.series.iter())
                .flat_map(|s| s.x.iter().zip(&s.y))
                .map(|(x, y)| (x.to_bits(), y.to_bits()))
                .collect()
        };
        let before = drawing(&it);
        // Move the first angle to 0 degrees and fire its slider: the drawing and the angle box
        // below it follow.
        it.controls[sliders[0]].value = 0.0;
        it.fire_control(sliders[0]).unwrap();
        assert!(it.controls.iter().any(|c| c.strings.first().is_some_and(|t| t == "0.00")));
        assert_ne!(drawing(&it), before, "the arm did not move");
    }

    #[test]
    fn exam_programs_of_digital_control_run_and_open_by_link() {
        for p in CXC_PROGRAMS {
            let (name, src) = resolve(&slugify(p.name)).unwrap_or_else(|| panic!("no link for {}", p.name));
            assert_eq!(name, p.name);
            let mut it = Interp::new();
            if let Err(e) = it.run(&src) {
                panic!("{}: {e}", p.name);
            }
            let out = it.take_output();
            if p.name == "ep2_parcial" {
                // Ragazzini: the controller and the closed loop it gives back.
                assert!(out.contains("0.2 z^2 - 0.14 z + 0.02") && out.contains("z^2 - 0.6 z - 0.4"), "{out}");
                assert!(out.contains("diferencia = ") && it.figures.len() == 3);
            } else {
                // The convolution and the transposed form matching H(z), as code and as blocks.
                assert!(out.contains("1   3   4   4   2   1") && out.contains("diferencia_maxima = 0"), "{out}");
                assert_eq!(it.figures.len(), 3);
            }
        }
        assert_eq!(programs_of(SUBJECTS.iter().find(|s| s.name == "Control por computador").unwrap()).len(), 2);
    }

    #[test]
    fn an_example_as_a_script_runs_too() {
        let mut it = Interp::new();
        it.run(&SUBJECTS[0].examples[0].script()).unwrap();
        assert!(it.vars.contains_key("idx"));
    }

    #[test]
    fn slugify_folds_accents_and_spaces() {
        assert_eq!(slugify("Ingeniería de control"), "ingenieria-de-control");
        assert_eq!(slugify("Señales y Fourier"), "senales-y-fourier");
        assert_eq!(slugify("dibujo_pos"), "dibujo-pos");
    }

    #[test]
    fn resolve_finds_subjects_and_programs() {
        // A subject slug resolves to its first example as a runnable script.
        let (_, src) = resolve("ingenieria-de-control").expect("subject by slug");
        let mut it = Interp::new();
        it.run(&src).expect("the resolved example runs");
        // An explicit example index within a subject.
        assert!(resolve("matematicas-i.2").is_some());
        // A robotics program by its file name.
        let (name, _) = resolve("dibujo_pos").expect("program by name");
        assert_eq!(name, "dibujo_pos");
        // An unknown slug resolves to nothing.
        assert!(resolve("no-existe-esta-asignatura").is_none());
    }
}
