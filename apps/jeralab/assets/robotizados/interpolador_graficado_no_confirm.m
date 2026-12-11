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
            Vx = zeros(1,n); Vy = zeros(1,n);
        end
    else
        % Entrada por ángulos
        fprintf('\n--- ÁNGULOS INICIALES ---\n');
        theta1_ini = deg2rad(input('θ1 inicial (grados): '));
        theta2_ini = deg2rad(input('θ2 inicial (grados): '));
        fprintf('\n--- ÁNGULOS FINALES ---\n');
        theta1_fin = deg2rad(input('θ1 final (grados): '));
        theta2_fin = deg2rad(input('θ2 final (grados): '));
        X_ini = L1*cos(theta1_ini) + L2*cos(theta1_ini + theta2_ini);
        Y_ini = L1*sin(theta1_ini) + L2*sin(theta1_ini + theta2_ini);
        X_fin = L1*cos(theta1_fin) + L2*cos(theta1_fin + theta2_fin);
        Y_fin = L1*sin(theta1_fin) + L2*sin(theta1_fin + theta2_fin);
        fprintf('\nPunto final (X, Y): (%.2f, %.2f)\n', X_fin, Y_fin);
        X = [X_ini, X_fin];
        Y = [Y_ini, Y_fin];
        T = [0, input('Duración total (s): ')];
        Vx = [0, 0]; Vy = [0, 0];
    end

    % Interpolación
    [t_all, x_all, y_all] = interpolar(X, Y, T, Vx, Vy, tipo);

    % Cinemática inversa
    [theta1_all, theta2_all] = inversa(x_all, y_all, L1, L2);

    % Crear figura de animación
    fig = figure('Name', 'Trayectoria del Robot', 'NumberTitle', 'off');
    set(fig, 'Position', [100 100 700 600]);
    ax = axes('Parent', fig, 'Units', 'normalized', 'Position', [0.15 0.2 0.8 0.75]);
    axis(ax, 'equal'); axis(ax, [-L1-L2, L1+L2, -L1-L2, L1+L2]);
    grid(ax,'on'); xlabel(ax,'X'); ylabel(ax,'Y');
    title(ax,'Trayectoria del Brazo Robótico');

    % Ejecutar animación
    animar(theta1_all, theta2_all, x_all, y_all, L1, L2, ax);

    % Botón para repetir
    uicontrol('Style','pushbutton','String','Repetir Animación',...
        'Position',[20 20 150 30],...
        'Callback',@(src,event) animar(theta1_all, theta2_all, x_all, y_all, L1, L2, ax));

    % Mostrar dinámicas
    graficar_dinamica(t_all, x_all, y_all);

    %% --- CONSULTA INTERACTIVA ---
    fprintf('\n--- CONSULTA INTERACTIVA DE LA TRAYECTORIA ---\n');
    fprintf('Escriba un valor de tiempo t para consultar posición, velocidad y aceleración.\n');
    fprintf('Escriba "fin" para salir.\n');

    % Calcular velocidad y aceleración
    dtm = mean(diff(t_all));
    vx_all = [0, diff(x_all)/dtm];
    vy_all = [0, diff(y_all)/dtm];
    ax_all = [0, diff(vx_all)/dtm];
    ay_all = [0, diff(vy_all)/dtm];

    while true
        entrada = input('\nIngrese el tiempo t (o "fin"): ', 's');
        if strcmpi(entrada, 'fin')
            disp('Fin de la consulta interactiva.');
            break;
        end
        tconsulta = str2double(entrada);
        if isnan(tconsulta)
            disp('Entrada no válida. Intente de nuevo.');
            continue;
        end
        if tconsulta < min(t_all) || tconsulta > max(t_all)
            disp('Ese tiempo no está dentro del rango de la trayectoria.');
            continue;
        end
        [~, idx] = min(abs(t_all - tconsulta));
        fprintf('En t = %.3f:\n', t_all(idx));
        fprintf('  Posición:   X = %.4f, Y = %.4f\n', x_all(idx), y_all(idx));
        fprintf('  Velocidad: Vx = %.4f, Vy = %.4f\n', vx_all(idx), vy_all(idx));
        fprintf('  Aceleración: Ax = %.4f, Ay = %.4f\n', ax_all(idx), ay_all(idx));
    end
end

%% --- FUNCIÓN INTERPOLAR ---
function [t_all, x_all, y_all] = interpolar(X, Y, T, Vx, Vy, tipo)
    t_all = linspace(T(1), T(end), 200);
    x_all = zeros(1, length(t_all));
    y_all = zeros(1, length(t_all));

    for i = 1:length(T)-1
        idx = find(t_all >= T(i) & t_all <= T(i+1));
        t_seg = t_all(idx);
        tau = (t_seg - T(i)) / (T(i+1) - T(i));

        if tipo == 1  % Lineal
            x_all(idx) = X(i) + tau * (X(i+1) - X(i));
            y_all(idx) = Y(i) + tau * (Y(i+1) - Y(i));
        else  % Cúbico
            h = T(i+1) - T(i);
            a0x = X(i);
            a1x = Vx(i);
            a2x = (3*(X(i+1)-X(i))/h^2) - (2*Vx(i)+Vx(i+1))/h;
            a3x = (-2*(X(i+1)-X(i))/h^3) + (Vx(i)+Vx(i+1))/h^2;
            x_all(idx) = a0x + a1x*tau*h + a2x*(tau*h).^2 + a3x*(tau*h).^3;

            a0y = Y(i);
            a1y = Vy(i);
            a2y = (3*(Y(i+1)-Y(i))/h^2) - (2*Vy(i)+Vy(i+1))/h;
            a3y = (-2*(Y(i+1)-Y(i))/h^3) + (Vy(i)+Vy(i+1))/h^2;
            y_all(idx) = a0y + a1y*tau*h + a2y*(tau*h).^2 + a3y*(tau*h).^3;
        end
    end
end

%% --- FUNCIÓN CINEMÁTICA INVERSA ---
function [theta1, theta2] = inversa(x, y, L1, L2)
    n = length(x);
    theta1 = zeros(1, n);
    theta2 = zeros(1, n);

    for i = 1:n
        cos_theta2 = (x(i)^2 + y(i)^2 - L1^2 - L2^2) / (2*L1*L2);

        % Para evitar valores fuera del rango [-1, 1] por error numérico
        cos_theta2 = max(min(cos_theta2, 1), -1);

        theta2(i) = atan2(sqrt(1 - cos_theta2^2), cos_theta2);  % Solución "codo arriba"
        k1 = L1 + L2*cos(theta2(i));
        k2 = L2*sin(theta2(i));
        theta1(i) = atan2(y(i), x(i)) - atan2(k2, k1);
    end
end

%% --- FUNCIÓN ANIMAR ---
function animar(theta1, theta2, x, y, L1, L2, ax)
    cla(ax);
    hold(ax, 'on');

    n = length(theta1);

    for i = 1:n
        % Posiciones de los puntos
        x0 = 0; y0 = 0;
        x1 = L1*cos(theta1(i));
        y1 = L1*sin(theta1(i));
        x2 = x1 + L2*cos(theta1(i) + theta2(i));
        y2 = y1 + L2*sin(theta1(i) + theta2(i));

        % Limpiar y configurar ejes
        cla(ax);
        axis(ax, 'equal');
        axis(ax, [-L1-L2, L1+L2, -L1-L2, L1+L2]);
        grid(ax,'on');
        xlabel(ax,'X'); ylabel(ax,'Y');
        title(ax,'Animación del Brazo Robótico');

        % Dibujar eslabones
        plot(ax, [x0 x1], [y0 y1], 'b-', 'LineWidth', 3);
        plot(ax, [x1 x2], [y1 y2], 'r-', 'LineWidth', 3);

        % Dibujar articulaciones
        plot(ax, x0, y0, 'ko', 'MarkerSize', 8, 'MarkerFaceColor', 'k');
        plot(ax, x1, y1, 'ko', 'MarkerSize', 8, 'MarkerFaceColor', 'k');
        plot(ax, x2, y2, 'ko', 'MarkerSize', 8, 'MarkerFaceColor', 'k');

        % Dibujar trayectoria
        plot(ax, x, y, 'g--');

        drawnow;
        pause(0.02);
    end
    hold(ax, 'off');
end

%% --- FUNCIÓN GRAFICAR DINÁMICA ---
function graficar_dinamica(t_all, x_all, y_all)
    figure('Name','Posición, Velocidad y Aceleración','NumberTitle','off');
    subplot(3,1,1)
    plot(t_all, x_all, 'b', t_all, y_all, 'r');
    legend('X','Y'); title('Posición'); xlabel('Tiempo (s)'); grid on;

    dtm = mean(diff(t_all));
    vx = [0, diff(x_all)/dtm];
    vy = [0, diff(y_all)/dtm];

    subplot(3,1,2)
    plot(t_all, vx, 'b', t_all, vy, 'r');
    legend('Vx','Vy'); title('Velocidad'); xlabel('Tiempo (s)'); grid on;

    ax = [0, diff(vx)/dtm];
    ay = [0, diff(vy)/dtm];

    subplot(3,1,3)
    plot(t_all, ax, 'b', t_all, ay, 'r');
    legend('Ax','Ay'); title('Aceleración'); xlabel('Tiempo (s)'); grid on;
end

