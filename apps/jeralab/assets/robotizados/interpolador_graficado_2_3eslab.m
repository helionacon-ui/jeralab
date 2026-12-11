function robot_interactivo
    % Elección del número de eslabones
    n_links = input('Número de eslabones (2 o 3): ');
    if n_links ~= 2 && n_links ~= 3
        error('Solo se soportan 2 o 3 eslabones.');
    end

    % Longitudes
    L = zeros(1,n_links);
    for i = 1:n_links
        L(i) = input(sprintf('Longitud L%d: ', i));
    end

    % Modo de entrada
    fprintf('\nModo de entrada:\n');
    fprintf('1. Por puntos (X, Y)\n');
    fprintf('2. Por ángulos de las articulaciones\n');
    modo = input('Seleccione el modo (1 o 2): ');

    % Tipo de interpolador
    fprintf('\nInterpolador:\n');
    fprintf('1. Lineal\n');
    fprintf('2. Cúbico\n');
    tipo = input('Seleccione el tipo de interpolador (1 o 2): ');

    if modo == 1
        % Entrada por puntos
        n = input('Número de puntos de la trayectoria: ');
        X = zeros(1,n); Y = zeros(1,n); T = zeros(1,n);
        Vx = zeros(1,n); Vy = zeros(1,n);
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
            Vx(:) = 0;
            Vy(:) = 0;
        end

    else
        % Entrada por ángulos iniciales y finales
        fprintf('\n--- ÁNGULOS INICIALES ---\n');
        theta_ini = zeros(1, n_links);
        for j = 1:n_links
            theta_ini(j) = deg2rad(input(sprintf('θ%d inicial (grados): ', j)));
        end

        fprintf('\n--- ÁNGULOS FINALES ---\n');
        theta_fin = zeros(1, n_links);
        for j = 1:n_links
            theta_fin(j) = deg2rad(input(sprintf('θ%d final (grados): ', j)));
        end

        % Cinemática directa para extremos
        [X_ini, Y_ini] = directa(theta_ini, L);
        [X_fin, Y_fin] = directa(theta_fin, L);

        fprintf('\nPunto inicial (X, Y): (%.2f, %.2f)\n', X_ini, Y_ini);
        fprintf('Punto final (X, Y): (%.2f, %.2f)\n', X_fin, Y_fin);

        X = [X_ini, X_fin];
        Y = [Y_ini, Y_fin];
        T = [0, input('Duración total (s): ')];
        Vx = [0, 0];
        Vy = [0, 0];
    end

    % Interpolación
    [t_all, x_all, y_all] = interpolar(X, Y, T, Vx, Vy, tipo);

    % Cinemática inversa
    theta_all = inversa(x_all, y_all, L);

    % Animación
    fig = figure('Name', 'Trayectoria del Robot', 'NumberTitle', 'off');
    set(fig, 'Position', [100 100 700 600]);
    ax = axes('Parent', fig, 'Units', 'normalized', ...
        'Position', [0.15 0.2 0.8 0.75]);
    axis(ax, 'equal');
    alcance = sum(L);
    axis(ax, [-alcance, alcance, -alcance, alcance]);
    grid(ax, 'on');
    xlabel(ax, 'X'); ylabel(ax, 'Y');
    title(ax, 'Trayectoria del Brazo Robótico');

    % Ejecutar animación
    animar(theta_all, x_all, y_all, L, ax);

    % Botón para repetir animación
    uicontrol('Style', 'pushbutton', 'String', 'Repetir Animación',...
        'Position', [20 20 150 30],...
        'Callback', @(src, event) animar(theta_all, x_all, y_all, L, ax));

    % Gráficas de dinámica
    graficar_dinamica(t_all, x_all, y_all);

    % Consulta interactiva
    consulta_interactiva(t_all, x_all, y_all, theta_all, n_links);
end

function [X, Y] = directa(theta, L)
    X = 0; Y = 0;
    ang = 0;
    for i = 1:length(L)
        ang = ang + theta(i);
        X = X + L(i) * cos(ang);
        Y = Y + L(i) * sin(ang);
    end
end

function [t_all, x_all, y_all] = interpolar(X, Y, T, Vx, Vy, tipo)
    n = length(X);
    t_all = []; x_all = []; y_all = [];

    for i = 2:n
        t0 = T(i-1); t1 = T(i);
        dt = linspace(0, t1-t0, 50);
        t_seg = dt + t0;

        if tipo == 1
            ax = (X(i)-X(i-1)) / (t1-t0);
            ay = (Y(i)-Y(i-1)) / (t1-t0);
            x_seg = X(i-1) + ax * dt;
            y_seg = Y(i-1) + ay * dt;
        else
            vx0 = Vx(i-1); vx1 = Vx(i);
            vy0 = Vy(i-1); vy1 = Vy(i);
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

function theta_all = inversa(x_all, y_all, L)
    n_links = length(L);
    theta_all = zeros(n_links, length(x_all));

    for i = 1:length(x_all)
        Xp = x_all(i);
        Yp = y_all(i);
        D = sqrt(Xp^2 + Yp^2);

        if n_links == 2
            if D > sum(L) || D < abs(L(1)-L(2))
                warning('Punto fuera del alcance: (%.2f, %.2f)', Xp, Yp);
                continue;
            end
            cos_t2 = (Xp^2 + Yp^2 - L(1)^2 - L(2)^2) / (2 * L(1) * L(2));
            cos_t2 = max(-1, min(1, cos_t2));
            theta2 = acos(cos_t2);
            k1 = L(1) + L(2)*cos(theta2);
            k2 = L(2)*sin(theta2);
            theta1 = atan2(Yp, Xp) - atan2(k2, k1);
            theta_all(:, i) = [theta1; theta2];

        elseif n_links == 3
            if D > sum(L)
                warning('Punto fuera del alcance: (%.2f, %.2f)', Xp, Yp);
                continue;
            end
            ang_total = atan2(Yp, Xp);
            t_total = ang_total;
            theta_all(:, i) = repmat(t_total / n_links, n_links, 1);
        else
            error('Solo se soportan 2 o 3 eslabones.');
        end
    end
end

function animar(theta_all, x_all, y_all, L, ax)
    n_links = length(L);
    for i = 1:size(theta_all,2)
        cla(ax);
        x_pos = zeros(1, n_links+1);
        y_pos = zeros(1, n_links+1);
        ang = 0;
        for j = 1:n_links
            ang = ang + theta_all(j,i);
            x_pos(j+1) = x_pos(j) + L(j)*cos(ang);
            y_pos(j+1) = y_pos(j) + L(j)*sin(ang);
        end
        plot(ax, x_pos, y_pos, 'ko-', 'LineWidth', 2, 'MarkerFaceColor', 'b');
        hold(ax, 'on');
        plot(ax, x_all, y_all, 'r--');
        alcance = sum(L);
        axis(ax, 'equal');
        axis(ax, [-alcance, alcance, -alcance, alcance]);
        grid(ax, 'on');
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

function consulta_interactiva(t_all, x_all, y_all, theta_all, n_links)
    fprintf('\nCONSULTA INTERACTIVA DE PUNTOS EN LA TRAYECTORIA\n');
    fprintf('Escriba un tiempo dentro del rango [%.2f, %.2f] o "fin" para salir.\n', ...
        t_all(1), t_all(end));
    while true
        s = input('t = ', 's');
        if strcmpi(s, 'fin')
            disp('Fin de consulta interactiva.');
            break;
        end
        t_val = str2double(s);
        if isnan(t_val)
            disp('Entrada inválida. Escriba un número o "fin".');
            continue;
        end
        if t_val < t_all(1) || t_val > t_all(end)
            fprintf('Tiempo fuera del rango.\n');
            continue;
        end
        idx = find(t_all >= t_val, 1, 'first');
        fprintf('t = %.3f s\n', t_all(idx));
        fprintf('  X = %.3f\n', x_all(idx));
        fprintf('  Y = %.3f\n', y_all(idx));
        for k = 1:n_links
            fprintf('  θ%d = %.2f deg\n', k, rad2deg(theta_all(k,idx)));
        end
    end
end

