%interpolador cubio o lineal datos tipo%
clc; clear;

fprintf('--- INTERPOLADOR DE TRAYECTORIAS ---\n');

% Elegir tipo de interpolador
fprintf('1. Interpolador Lineal\n');
fprintf('2. Interpolador Cúbico\n');
tipo = input('Seleccione el tipo de interpolador (1 o 2): ');

% Elegir cantidad de puntos
modo = input('¿Desea usar 1 segmento (2 puntos) o varios puntos? (1 = segmento, 2 = varios): ');

% Ingreso de datos
if modo == 1
    n = 2;
else
    n = input('Ingrese el número de puntos: ');
end

% Inicializar vectores
q = zeros(1, n);
t = zeros(1, n);
if tipo == 2
    v = zeros(1, n);
end

% Captura de datos
fprintf('\n--- Ingreso de datos ---\n');
for i = 1:n
    fprintf('\nPunto %d:\n', i);
    q(i) = input(sprintf('  Posición q%d: ', i-1));
    t(i) = input(sprintf('  Tiempo t%d: ', i-1));
    if tipo == 2
        v(i) = input(sprintf('  Velocidad dq%d: ', i-1));
    end
end

% Inicializar trayectoria global
ttotal = [];
qtotal = [];
dqtotal = [];
ddqtotal = [];

% Recorrer segmentos
for i = 2:n
    t0 = t(i-1);
    t1 = t(i);
    T = t1 - t0;
    tseg = linspace(t0, t1, 100);
    dt = tseg - t0;

    % Interpolador LINEAL
    if tipo == 1
        a = q(i-1);
        b = (q(i) - q(i-1)) / T;
        qseg = a + b * dt;
        dqseg = b * ones(size(dt));
        ddqseg = zeros(size(dt)); % aceleración cero entre puntos
    else
        % Interpolador CÚBICO
        q0 = q(i-1); q1 = q(i);
        v0 = v(i-1); v1 = v(i);
        a = q0;
        b = v0;
        c = (3*(q1 - q0)/T^2) - (2*v0 + v1)/T;
        d = (-2*(q1 - q0)/T^3) + (v0 + v1)/T^2;

        qseg = a + b*dt + c*dt.^2 + d*dt.^3;
        dqseg = b + 2*c*dt + 3*d*dt.^2;
        ddqseg = 2*c + 6*d*dt;
    end

    % Acumular datos para graficar
    ttotal = [ttotal, tseg];
    qtotal = [qtotal, qseg];
    dqtotal = [dqtotal, dqseg];
    ddqtotal = [ddqtotal, ddqseg];
end

% Graficar resultados
figure;
subplot(3,1,1);
plot(ttotal, qtotal, 'b', 'LineWidth', 2);
title('Posición q(t)');
xlabel('Tiempo (s)');
ylabel('q(t)');
grid on;

subplot(3,1,2);
plot(ttotal, dqtotal, 'g', 'LineWidth', 2);
title('Velocidad dq(t)');
xlabel('Tiempo (s)');
ylabel('dq(t)');
grid on;

subplot(3,1,3);
plot(ttotal, ddqtotal, 'r', 'LineWidth', 2);
title('Aceleración ddq(t)');
xlabel('Tiempo (s)');
ylabel('ddq(t)');
grid on;
