%% Examen de prácticas 2 (15/12/2026) · Control por Computador
% Ejecuta sección a sección (%%) para ver cada paso. La última sección abre el modelo de
% bloques de la forma directa II traspuesta y lo simula.

%% Ejercicio 1 · Convolución y[n] = x[n] * h[n]
% x[-1] = 1, x[0] = 2, x[1] = 1, x[2] = 1  ->  x empieza en n = -1
% h[0] = h[1] = h[2] = 1                    ->  h empieza en n = 0
x  = [1 2 1 1];   nx = -1:2;     % valores de x y sus índices n
h  = [1 1 1];     nh = 0:2;      % valores de h y sus índices n
y  = conv(x, h)                  % multiplica y suma como en la tabla deslizante
% El primer índice de y es la suma de los primeros índices: -1 + 0 = -1.
% El último es la suma de los últimos: 2 + 2 = 4. Longitud: 4 + 3 - 1 = 6 muestras.
ny = (nx(1) + nh(1)) : (nx(end) + nh(end))
figure;
subplot(3,1,1); stem(nx, x, 'filled'); grid on; title('x[n]'); xlim([-2 5]);
subplot(3,1,2); stem(nh, h, 'filled'); grid on; title('h[n]'); xlim([-2 5]);
subplot(3,1,3); stem(ny, y, 'filled'); grid on; title('y[n] = x[n] * h[n]'); xlim([-2 5]); xlabel('n');

% Comprobación a mano de cada muestra: y[n] = suma de x[k] h[n-k]
for k = 1:length(ny)
    fprintf('y[%d] = %g\n', ny(k), y(k));
end

%% Ejercicio 2 · H(z) = (1/2) / ((z - 1/2)^2 + 1/4)
% Desarrollo del denominador: (z - 1/2)^2 + 1/4 = z^2 - z + 1/4 + 1/4 = z^2 - z + 1/2
num = 0.5;
den = [1 -1 0.5];
T   = 1;                           % periodo de muestreo (en el enunciado no se da: vale 1)
H   = tf(num, den, T)              % H(z) en potencias positivas de z
polos = roots(den)                 % 0,5 ± 0,5j
modulo_polos = abs(polos)          % 0,7071 < 1  ->  estable
ganancia_final = dcgain(H)         % H(1) = 0,5 / (1 - 1 + 0,5) = 1

% En potencias de z^-1 (la forma que usan las realizaciones):
% H(z) = 0,5 z^-2 / (1 - z^-1 + 0,5 z^-2)
b = [0 0 0.5];                     % b0 b1 b2
a = [1 -1 0.5];                    % 1  a1 a2

%% Forma directa II traspuesta, programada muestra a muestra
% y[n]  = b0 x[n] + s1[n-1]
% s1[n] = b1 x[n] - a1 y[n] + s2[n-1]
% s2[n] = b2 x[n] - a2 y[n]
N  = 20;
xn = ones(1, N);                   % entrada escalón
yt = zeros(1, N);
s1 = 0; s2 = 0;                    % los dos retardos empiezan a cero
for n = 1:N
    yt(n) = b(1)*xn(n) + s1;
    s1    = b(2)*xn(n) - a(2)*yt(n) + s2;
    s2    = b(3)*xn(n) - a(3)*yt(n);
end
yt

%% Respuesta escalón directa de H(z) y comparación
yf = filter(b, a, xn);             % la ecuación en diferencias y[n] = y[n-1] - 0,5 y[n-2] + 0,5 x[n-2]
diferencia_maxima = max(abs(yt - yf))   % 0: las dos realizaciones dan lo mismo
ys = step(H, N-1);                 % respuesta escalón de la función de transferencia
diferencia_step = max(abs(ys(:)' - yf)) % 0 también
figure;
stem(0:N-1, yf, 'filled'); hold on;
stairs(0:N-1, yt, 'r--'); hold off; grid on;
legend('H(z) directa', 'forma directa II traspuesta');
title('Respuesta escalón: las dos coinciden'); xlabel('n');

%% Modelo de bloques: la forma directa II traspuesta dibujada con retardos, ganancias y sumas
% Abre la pestaña MODELO: arriba la realización (b0, b1, b2, z^-1, a1, a2) y abajo la misma H(z)
% en un solo bloque. Toca el osciloscopio para ver las dos respuestas escalón superpuestas.
open_system('ep2_directa_ii_t')
out = sim('ep2_directa_ii_t');
figure; plot(out.tout, out.simout); grid on;
legend('directa II traspuesta', 'H(z) en un bloque'); xlabel('t (s)');
title('Modelo de bloques: las dos salidas coinciden');
