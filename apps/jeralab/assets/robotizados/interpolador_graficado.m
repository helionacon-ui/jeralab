function trayectoria_robot_unica()
    clc; clear;

    fprintf('--- TRAZADO DE TRAYECTORIA PARA BRAZO ROBÓTICO ---\n');

    % Parámetros del robot
    L1 = input('Longitud L1: ');
    L2 = input('Longitud L2: ');

    % Modo de entrada
    fprintf('\nModo de entrada:\n');
    fprintf('1. Por puntos (X, Y)\n');
    fprintf('2. Por ángulos (θ1, θ2)\n');
    modo = input('Seleccione el modo (1 o 2): ');

    % Tipo de interpolador
    fprintf('\nInterpolador:\n');
    fprintf('1. Lineal\n');
    fprintf('2. Cúbico\n');
    tipo = input('Seleccione el tipo de interpolador (1 o 2): ');

    if modo == 1
        % Entrada por puntos
        n = input('Número de puntos de la trayectoria: ');
        X = zeros(1,n); Y = zeros(1,n); T = zeros(1,n); Vx = zeros(1,n); Vy = zeros(1,n);
        for i = 1:n
            fprintf('\nPunto %d:\n', i);
            X(i) = input('  X: ');
            Y(i) = input('  Y: ');
            T(i) = input('  Tiempo t: ');
            if tipo == 2
                Vx(i) = input('  Velocidad X: ');
                Vy(i) = input('  Velocidad Y: ');
            end
        end
        if tipo == 1
            Vx = zeros(1,n);
            Vy = zeros(1,n);
        end
    else
        % Entrada por ángulos
        fprintf('\n--- ÁNGULOS INICIALES ---\n');
        theta1_ini = deg2rad(input('θ1 inicial (grados): '));
        theta2_ini = deg2rad(input('θ2 inicial (grados): '));

        fprintf('\n--- ÁNGULOS FINALES ---\n');
        theta1_fin = deg2rad(input('θ1 final (grados): '));
        theta2_fin = deg2rad(input('θ2 final (grados): '));

        % Cinemática directa
        X_ini = L1*cos(theta1_ini) + L2*cos(theta1_ini + theta2_ini);
        Y_ini = L1*sin(theta1_ini) + L2*sin(theta1_ini + theta2_ini);
        X_fin = L1*cos(theta1_fin) + L2*cos(theta1_fin + theta2_fin);
        Y_fin = L1*sin(theta1_fin) + L2*sin(theta1_fin + theta2_fin);

        fprintf('\nPunto final (X, Y): (%.2f, %.2f)\n', X_fin, Y_fin);

        X = [X_ini, X_fin];
        Y = [Y_ini, Y_fin];
        T = [0, input('Duración total (s): ')];
        Vx = [0, 0];
        Vy = [0, 0];
    end

    % Interpolación
    [t_all, x_all, y_all] = interpolar(X, Y, T, Vx, Vy, tipo);

    % Cinemática inversa
    [theta1_all, theta2_all] = inversa(x_all, y_all, L1, L2);

    % Crear figura de animación
    fig = figure('Name', 'Trayectoria del Robot', 'NumberTitle', 'off');
    set(fig, 'Position', [100 100 700 600]);

    % Ejes de animación
    ax = axes('Parent', fig, 'Units', 'normalized', ...
        'Position', [0.15 0.2 0.8 0.75]);
    axis(ax, 'equal');
    axis(ax, [-L1-L2, L1+L2, -L1-L2, L1+L2]);
    grid(ax, 'on');
    xlabel(ax, 'X'); ylabel(ax, 'Y');
    title(ax, 'Trayectoria del Brazo Robótico');

    % Ejecutar primera animación
    animar(theta1_all, theta2_all, x_all, y_all, L1, L2, ax);

    % Botón de repetir animación
    uicontrol('Style', 'pushbutton', 'String', 'Repetir Animación',...
        'Position', [20 20 150 30],...
        'Callback', @(src, event) animar(theta1_all, theta2_all, x_all, y_all, L1, L2, ax));

    % Mostrar gráficos de dinámica
    graficar_dinamica(t_all, x_all, y_all);
end

function [t_all, x_all, y_all] = interpolar(X, Y, T, Vx, Vy, tipo)
    n = length(X);
    t_all = []; x_all = []; y_all = [];

    for i = 2:n
        t0 = T(i-1); t1 = T(i); dt = linspace(0, t1-t0, 50);
        t_seg = dt + t0;

        if tipo == 1
            ax = (X(i)-X(i-1)) / (t1-t0);
            ay = (Y(i)-Y(i-1)) / (t1-t0);
            x_seg = X(i-1) + ax * dt;
            y_seg = Y(i-1) + ay * dt;
        else
            vx0 = Vx(i-1); vx1 = Vx(i); vy0 = Vy(i-1); vy1 = Vy(i);
            Tval = t1 - t0;

            a0x = X(i-1);
            a1x = vx0;
            a2x = (3*(X(i)-X(i-1))/Tval^2) - (2*vx0 + vx1)/Tval;
            a3x = (-2*(X(i)-X(i-1))/Tval^3) + (vx0 + vx1)/Tval^2;

            a0y = Y(i-1);
            a1y = vy0;
            a2y = (3*(Y(i)-Y(i-1))/Tval^2) - (2*vy0 + vy1)/Tval;
            a3y = (-2*(Y(i)-Y(i-1))/Tval^3) + (vy0 + vy1)/Tval^2;

            x_seg = a0x + a1x*dt + a2x*dt.^2 + a3x*dt.^3;
            y_seg = a0y + a1y*dt + a2y*dt.^2 + a3y*dt.^3;
        end

        t_all = [t_all, t_seg];
        x_all = [x_all, x_seg];
        y_all = [y_all, y_seg];
    end
end

function [theta1_all, theta2_all] = inversa(x_all, y_all, L1, L2)
    theta1_all = zeros(size(x_all));
    theta2_all = zeros(size(x_all));

    for i = 1:length(x_all)
        Xp = x_all(i); Yp = y_all(i);
        D = sqrt(Xp^2 + Yp^2);
        if D > L1 + L2 || D < abs(L1 - L2)
            warning('Punto fuera del alcance: (%.2f, %.2f)', Xp, Yp);
            continue;
        end
        cos_t2 = (Xp^2 + Yp^2 - L1^2 - L2^2) / (2 * L1 * L2);
        cos_t2 = max(-1, min(1, cos_t2));
        theta2 = acos(cos_t2);
        k1 = L1 + L2 * cos(theta2);
        k2 = L2 * sin(theta2);
        theta1 = atan2(Yp, Xp) - atan2(k2, k1);

        theta1_all(i) = theta1;
        theta2_all(i) = theta2;
    end
end

function animar(theta1_all, theta2_all, x_all, y_all, L1, L2, ax)
    for i = 1:length(theta1_all)
        cla(ax);
        t1 = theta1_all(i); t2 = theta2_all(i);
        x0 = 0; y0 = 0;
        x1 = L1 * cos(t1); y1 = L1 * sin(t1);
        x2 = x1 + L2 * cos(t1 + t2);
        y2 = y1 + L2 * sin(t1 + t2);

        plot(ax, [x0 x1 x2], [y0 y1 y2], 'ko-', 'LineWidth', 2, 'MarkerFaceColor', 'b');
        hold(ax, 'on');
        plot(ax, x_all, y_all, 'r--');
        axis(ax, 'equal');
        axis(ax, [-L1-L2, L1+L2, -L1-L2, L1+L2]);
        pause(0.01);
    end
end

function graficar_dinamica(t, x, y)
    dt = mean(diff(t));
    vx = [0, diff(x)/dt];
    vy = [0, diff(y)/dt];
    ax = [0, diff(vx)/dt];
    ay = [0, diff(vy)/dt];

    figure('Name','Dinámica de la Trayectoria','NumberTitle','off');

    subplot(3,1,1);
    plot(t, x, 'b', t, y, 'r');
    title('Posición vs Tiempo'); ylabel('Posición'); grid on; legend('X','Y');

    subplot(3,1,2);
    plot(t, vx, 'b', t, vy, 'r');
    title('Velocidad vs Tiempo'); ylabel('Velocidad'); grid on; legend('Vx','Vy');

    subplot(3,1,3);
    plot(t, ax, 'b', t, ay, 'r');
    title('Aceleración vs Tiempo'); ylabel('Aceleración'); xlabel('Tiempo [s]'); grid on; legend('Ax','Ay');
end

