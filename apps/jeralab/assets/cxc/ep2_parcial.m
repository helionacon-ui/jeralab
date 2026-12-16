%% Segundo parcial (15/12/2026) · Control por Computador · solución de referencia
% Ejecuta sección a sección (%%) para ver cada paso.

%% P1 · Lazo con 3 muestreadores: el álgebra con símbolos
% Cada muestreador convierte su señal de entrada en una señal «estrella» (con *).
% Las ecuaciones, ya en z (solo aparecen señales muestreadas):
%   E1* = R* - (G3 H2)* W*        (el error se muestrea justo después de restar)
%   X*  = A* E1*                  (A = G1/(1 + G1 H1): el lazo interno es continuo)
%   W*  = G2* X* + F*             (V = F(s) entra antes del muestreador de W)
%   Y   = G3* W*                  (Y(z) es la salida en los instantes de muestreo)
syms R F Az G2z G3z G3H2z W
% Metemos la 1.ª y la 2.ª en la 3.ª: W* = G2* A* (R* - (G3 H2)* W*) + F*  (una incógnita: W*)
W_z = solve(W == G2z*Az*(R - G3H2z*W) + F, W)
Y_z = simplify(G3z*W_z)
% Con F = 0 queda la función de transferencia del lazo:
G_z = simplify(subs(Y_z, F, 0) / R)

%% P1 · Un ejemplo con números (bloques inventados para verlo funcionar)
% G1 = 1/(s+1), H1 = 1  ->  A(s) = G1/(1+G1 H1) = 1/(s+2)
% G2 = 1/(s+1), G3 = 2/(s+3), H2 = 1, T = 0,2 s
T  = 0.2;
Az   = zstar([1], [1 2], T)          % Z{A(s)} con muestreador ideal (sin retenedor)
G2z  = zstar([1], [1 1], T)
G3z  = zstar([2], [1 3], T)
G3H2 = zstar([2], [1 3], T)          % (G3 H2)(z): aquí H2 = 1, así que coincide con G3(z)
Gz   = minreal(Az*G2z*G3z / (1 + Az*G2z*G3H2))
abs(pole(Gz))                        % todos < 1: el lazo del ejemplo es estable
figure; step(Gz, 4); grid on; title('P1 (ejemplo): y[k] ante un escalón en r');

%% P2 · Desplazamiento en frecuencia: F(z) = G(e^{alpha T} z)
% Ejemplo: g(t) = e^{-a t}  ->  G(s) = 1/(s+a),  G(z) = z/(z - e^{-aT})
a = 1; T2 = 0.5; alpha = 0.3 + 0.7i;  % alpha puede ser complejo
z0 = 1.7 + 0.4i;                      % un punto cualquiera dentro de la región de convergencia
k  = 0:400;
F_serie   = sum(exp(-(a + alpha)*k*T2) .* z0.^(-k))   % F(z0) sumando la serie de f(kT)
G_formula = (z0*exp(alpha*T2)) / (z0*exp(alpha*T2) - exp(-a*T2))  % G(e^{alpha T} z0)
diferencia = abs(F_serie - G_formula)                 % ~ 0

%% P2 · Corolario: alpha = j 2 pi n / T  ->  e^{alpha T} = 1  ->  F(z) = G(z)
% Dos señales distintas con las mismas muestras: el paso G(s) -> G(z) no es inyectivo.
ws = 2*pi/T2;                          % pulsación de muestreo
t  = 0:0.005:3;
g  = exp(-a*t);
f  = exp(-a*t) .* cos(ws*t);          % la parte real de e^{-j ws t} g(t): señal real
kk = 0:floor(3/T2);
figure;
plot(t, g, 'b', t, f, 'r'); hold on;
stem(kk*T2, exp(-a*kk*T2), 'k', 'filled'); hold off; grid on;
legend('g(t) = e^{-t}', 'f(t) = e^{-t} cos(\omega_s t)', 'muestras: iguales');
title('P2: distinta señal, mismas muestras (aliasing)'); xlabel('t (s)');

%% P3 · Ragazzini: datos
z  = tf('z', 1);                     % para escribir funciones de z tal cual (T = 1)
G  = (z + 2) / ((z - 0.5)*(z - 0.2))
zero(G)                              % -2: fuera del círculo unidad -> tiene que estar en H
pole(G)                              % 0,5 y 0,2: dentro -> se pueden cancelar
% Grado relativo de G: 2 - 1 = 1  ->  H necesita al menos un retardo (z^-1)

%% P3 · H(z) = K (z+2) / (z (z - 0,4)) y H(1) = 1
K = (1 - 0.4) / (1 + 2)              % de K*3/(1*0,6) = 1  ->  K = 0,2
H = K*(z + 2) / (z*(z - 0.4))
dcgain(H)                            % 1: error nulo ante escalón
uno_menos_H = minreal(1 - H)         % (z - 1)(z + 0,4) / (z (z - 0,4))
zero(uno_menos_H)                    % 1 y -0,4: el cero en z = 1 es el que anula el error

%% P3 · Controlador Gc = H / (G (1 - H))
Gc = minreal(H / (G*(1 - H)))         % 0,2 (z - 0,5)(z - 0,2) / ((z - 1)(z + 0,4))
[nc, dc] = tfdata(Gc, 'v')
% Ecuación en diferencias (dividiendo todo entre z^2):
% u[k] = 0,6 u[k-1] + 0,4 u[k-2] + 0,2 e[k] - 0,14 e[k-1] + 0,02 e[k-2]

%% P3 · Comprobación: lazo cerrado, error y mando
T_lazo = minreal(feedback(Gc*G, 1))   % tiene que salir H
N = 15;
r = ones(1, N); y = zeros(1, N); u = zeros(1, N); e = zeros(1, N);
% Simulación muestra a muestra: la planta como ecuación en diferencias
% G(z) = (z^-1 + 2 z^-2) / (1 - 0,7 z^-1 + 0,1 z^-2)
for n = 1:N
    y(n) = 0;
    if n > 1, y(n) = y(n) + 0.7*y(n-1) + u(n-1); end
    if n > 2, y(n) = y(n) - 0.1*y(n-2) + 2*u(n-2); end
    e(n) = r(n) - y(n);
    u(n) = 0.2*e(n);
    if n > 1, u(n) = u(n) + 0.6*u(n-1) - 0.14*e(n-1); end
    if n > 2, u(n) = u(n) + 0.4*u(n-2) + 0.02*e(n-2); end
end
y
u
figure;
subplot(2,1,1); stem(0:N-1, y, 'filled'); grid on; title('P3: salida y[k] (llega a 1, sin error)');
subplot(2,1,2); stem(0:N-1, u, 'filled'); grid on; title('P3: mando u[k] (acotado: estabilidad interna)'); xlabel('k');

%% Función auxiliar: transformada Z de G(s) con muestreador ideal (polos simples)
function Gz = zstar(num, den, T)
    [r, p] = residue(num, den);
    Gz = tf(0, 1, T);
    for i = 1:length(p)
        Gz = Gz + tf([r(i) 0], [1 -exp(p(i)*T)], T);
    end
end
