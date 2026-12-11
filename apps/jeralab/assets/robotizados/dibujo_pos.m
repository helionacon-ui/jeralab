function dibujocinet
    % Preguntar al usuario por los valores iniciales
    prompt = {'Longitud L1:', 'Longitud L2:', 'Ángulo θ1 (°):', 'Ángulo θ2 (°):'};
    dlg_title = 'Parámetros iniciales';
    num_lines = 1;
    defaultans = {'1','1','0','0'};
    answer = inputdlg(prompt, dlg_title, num_lines, defaultans);

    L1 = str2double(answer{1});
    L2 = str2double(answer{2});
    t1_inicial = str2double(answer{3});
    t2_inicial = str2double(answer{4});

    % Calcular posición inicial (Xd, Yd)
    rad1 = deg2rad(t1_inicial);
    rad2 = deg2rad(t2_inicial);
    x1 = L1 * cos(rad1);
    y1 = L1 * sin(rad1);
    Xd = x1 + L2 * cos(rad1 + rad2);
    Yd = y1 + L2 * sin(rad1 + rad2);

    % Crear figura
    f = figure('Name', 'Robot de 2 eslabones', 'Position', [100, 100, 1000, 600]);

    ax = axes('Parent', f, 'Position', [0.35 0.15 0.6 0.75]);
    axis equal;
    axis([-2.5 2.5 -2.5 2.5]);
    grid on;
    hold on;
    xlabel('X'); ylabel('Y');
    title('Robot de 2 eslabones');

    % --- CONTROLES INTERACTIVOS ---

    % Entrada X
    uicontrol('Style','text','String','X:',...
        'Units','normalized','Position',[0.05 0.9 0.05 0.04],'HorizontalAlignment','right');
    x_input = uicontrol('Style','edit','String',num2str(Xd),...
        'Units','normalized','Position',[0.11 0.9 0.1 0.04],...
        'Callback', @(~,~) actualizar_desde_xy());

    % Entrada Y
    uicontrol('Style','text','String','Y:',...
        'Units','normalized','Position',[0.05 0.84 0.05 0.04],'HorizontalAlignment','right');
    y_input = uicontrol('Style','edit','String',num2str(Yd),...
        'Units','normalized','Position',[0.11 0.84 0.1 0.04],...
        'Callback', @(~,~) actualizar_desde_xy());

    % Selector de solución
    uicontrol('Style','text','String','Modo:',...
        'Units','normalized','Position',[0.05 0.78 0.05 0.04],'HorizontalAlignment','right');
    sol_selector = uicontrol('Style','popupmenu','String',{'Codo abajo','Codo arriba'},...
        'Units','normalized','Position',[0.11 0.78 0.1 0.04],...
        'Callback', @(~,~) actualizar_desde_xy());

    % Sliders y entradas de texto para θ₁
    uicontrol('Style','text','String','θ₁ (°):',...
        'Units','normalized','Position',[0.05 0.66 0.1 0.04],'HorizontalAlignment','right');
    s1 = uicontrol('Style','slider','Min',-180,'Max',180,'Value',t1_inicial,...
        'SliderStep',[0.01/360 0.1/360],'Units','normalized',...
        'Position',[0.16 0.67 0.15 0.03],'Callback', @actualizar_desde_sliders);
    t1_input = uicontrol('Style','edit','String',num2str(t1_inicial),...
        'Units','normalized','Position',[0.05 0.62 0.1 0.04],...
        'Callback', @(~,~) actualizar_desde_t1_input());

    % Sliders y entradas de texto para θ₂
    uicontrol('Style','text','String','θ₂ (°):',...
        'Units','normalized','Position',[0.05 0.56 0.1 0.04],'HorizontalAlignment','right');
    s2 = uicontrol('Style','slider','Min',-180,'Max',180,'Value',t2_inicial,...
        'SliderStep',[0.01/360 0.1/360],'Units','normalized',...
        'Position',[0.16 0.57 0.15 0.03],'Callback', @actualizar_desde_sliders);
    t2_input = uicontrol('Style','edit','String',num2str(t2_inicial),...
        'Units','normalized','Position',[0.05 0.52 0.1 0.04],...
        'Callback', @(~,~) actualizar_desde_t2_input());

    actualizar_desde_sliders();

    function actualizar_desde_xy()
        X = str2double(get(x_input,'String'));
        Y = str2double(get(y_input,'String'));
        val = get(sol_selector, 'Value');

        D = sqrt(X^2 + Y^2);
        if D > (L1 + L2) || D < abs(L1 - L2)
            errordlg('Punto fuera del alcance','Error');
            return;
        end

        cos_t2 = (X^2 + Y^2 - L1^2 - L2^2) / (2 * L1 * L2);
        cos_t2 = max(-1, min(1, cos_t2));
        if val == 1
            t2 = acosd(cos_t2);
        else
            t2 = -acosd(cos_t2);
        end

        k1 = L1 + L2 * cosd(t2);
        k2 = L2 * sind(t2);
        t1 = atan2d(Y,X) - atan2d(k2,k1);

        set(s1,'Value',t1);
        set(s2,'Value',t2);
        set(t1_input, 'String', sprintf('%.2f', t1));
        set(t2_input, 'String', sprintf('%.2f', t2));
        dibujar_robot();
    end

    function actualizar_desde_sliders(~,~)
        t1 = get(s1,'Value');
        t2 = get(s2,'Value');

        set(t1_input, 'String', sprintf('%.2f', t1));
        set(t2_input, 'String', sprintf('%.2f', t2));

        rad1 = deg2rad(t1);
        rad2 = deg2rad(t2);
        x1 = L1 * cos(rad1);
        y1 = L1 * sin(rad1);
        x2 = x1 + L2 * cos(rad1 + rad2);
        y2 = y1 + L2 * sin(rad1 + rad2);

        set(x_input, 'String', num2str(x2));
        set(y_input, 'String', num2str(y2));

        dibujar_robot();
    end

    function actualizar_desde_t1_input()
        t1 = str2double(get(t1_input, 'String'));
        set(s1, 'Value', t1);
        actualizar_desde_sliders();
    end

    function actualizar_desde_t2_input()
        t2 = str2double(get(t2_input, 'String'));
        set(s2, 'Value', t2);
        actualizar_desde_sliders();
    end

    function dibujar_robot()
        cla(ax);
        axis(ax, [-2.5 2.5 -2.5 2.5]);

        t1 = deg2rad(get(s1,'Value'));
        t2 = deg2rad(get(s2,'Value'));

        x0 = 0; y0 = 0;
        x1 = L1 * cos(t1);
        y1 = L1 * sin(t1);
        x2 = x1 + L2 * cos(t1 + t2);
        y2 = y1 + L2 * sin(t1 + t2);

        ancho = 0.1;
        rect1 = crear_rectangulo([x0 y0], L1, ancho, t1);
        rect2 = crear_rectangulo([x1 y1], L2, ancho, t1 + t2);

        patch('XData', rect1(:,1), 'YData', rect1(:,2), ...
              'EdgeColor', 'blue', 'FaceColor', 'none', 'LineWidth', 2);
        patch('XData', rect2(:,1), 'YData', rect2(:,2), ...
              'EdgeColor', [1 0.5 0], 'FaceColor', 'none', 'LineWidth', 2);

        plot(ax, [x0 x1 x2], [y0 y1 y2], 'go', 'MarkerSize', 8, 'MarkerFaceColor', 'g');
        plot(ax, x2, y2, 'bo', 'MarkerSize', 10, 'MarkerFaceColor', 'b');

        quiver(ax, 0, 0, 1, 0, 0.5, 'r', 'LineWidth', 1.5);
        quiver(ax, 0, 0, 0, 1, 0.5, 'g', 'LineWidth', 1.5);
        text(ax, 1.1, 0, 'x', 'Color', 'r');
        text(ax, 0, 1.1, 'y', 'Color', 'g');

        xn = [cos(t1 + t2); sin(t1 + t2)];
        yn = [-sin(t1 + t2); cos(t1 + t2)];
        quiver(ax, x2, y2, xn(1), xn(2), 0.25, 'k', 'LineWidth', 1);
        quiver(ax, x2, y2, yn(1), yn(2), 0.25, 'k', 'LineWidth', 1);
        text(ax, x2 + 0.3*xn(1), y2 + 0.3*xn(2), 'x_n', 'Color', 'k');
        text(ax, x2 + 0.3*yn(1), y2 + 0.3*yn(2), 'y_n', 'Color', 'k');
    end

    function rect = crear_rectangulo(centro, largo, ancho, ang)
        p = [0 -ancho/2; largo -ancho/2; largo ancho/2; 0 ancho/2];
        R = [cos(ang) -sin(ang); sin(ang) cos(ang)];
        rotados = (R * p')';
        rect = rotados + centro;
    end
end
