clc;
clear;

% Paso 1: Número de ecuaciones y variables
n_ecuaciones = input('¿Cuántas ecuaciones (funciones) quieres ingresar?: ');
n_variables = input('¿Cuántas variables tita quieres usar (ej. tita1, tita2, ...)? ');

% Paso 2: Definir variables simbólicas tita1, tita2, ..., titaN
for i = 1:n_variables
    syms(sprintf('tita%d', i));
end

% Crear vector simbólico de variables
titas = sym([]);
for i = 1:n_variables
    titas = [titas; sym(sprintf('tita%d', i))];
end

% Paso 3: Crear diccionario de sustitución
subs_pairs = {};
for i = 1:n_variables
    key_s = ['s' num2str(i)];
    key_c = ['c' num2str(i)];
    val_s = ['sin(tita' num2str(i) ')'];
    val_c = ['cos(tita' num2str(i) ')'];
    subs_pairs(end+1,:) = {key_s, val_s};
    subs_pairs(end+1,:) = {key_c, val_c};
end

% Agregar combinaciones como s12, c123
for len = 2:n_variables
    idx = nchoosek(1:n_variables, len);
    for j = 1:size(idx,1)
        id = idx(j,:);
        label = sprintf('%d', id);
        name_s = ['s' label];
        name_c = ['c' label];
        expr = strjoin(arrayfun(@(x) sprintf('tita%d', x), id, 'UniformOutput', false), '+');
        subs_pairs(end+1,:) = {name_s, ['sin(' expr ')']};
        subs_pairs(end+1,:) = {name_c, ['cos(' expr ')']};
    end
end

% Ordenar reemplazos por longitud descendente del valor (para reemplazo seguro)
[~, order] = sort(cellfun(@length, subs_pairs(:,2)), 'descend');
subs_pairs = subs_pairs(order, :);

% Paso 4: Ingresar funciones con notación abreviada
fprintf('\nIntroduce tus %d funciones usando notación s1, c12, etc.:\n', n_ecuaciones);
funciones = sym([]);
for i = 1:n_ecuaciones
    f_str = input(sprintf('f%d(tita): ', i), 's');
    for k = 1:size(subs_pairs,1)
        f_str = strrep(f_str, subs_pairs{k,1}, subs_pairs{k,2});
    end
    funciones(i,1) = str2sym(f_str);
end

% Paso 5: Calcular Jacobiana simbólica
J = jacobian(funciones, titas);

% Paso 6: Mostrar Jacobiana con notación abreviada
J_simplificada = J;
for k = 1:size(subs_pairs,1)
    J_simplificada = subs(J_simplificada, str2sym(subs_pairs{k,2}), sym(subs_pairs{k,1}));
end

disp('--- Matriz Jacobiana con notación abreviada ---');
disp(J_simplificada);

% Paso 7: Preguntar si quiere evaluar con valores numéricos
resp = lower(input('¿Quieres introducir valores para los ángulos? (s/n): ', 's'));

if strcmp(resp, 's')
    tipo = lower(input('¿Los ángulos están en grados o radianes? (g/r): ', 's'));

    valores = zeros(1, n_variables);
    for i = 1:n_variables
        valores(i) = input(sprintf('Introduce el valor de tita%d: ', i));
    end

    if strcmp(tipo, 'g')
        valores = deg2rad(valores);  % Conversión a radianes
    end

    % Crear lista de sustituciones {tita1, valor1; tita2, valor2; ...}
    sustituciones = cell(n_variables, 2);
    for i = 1:n_variables
        sustituciones{i,1} = sym(sprintf('tita%d', i));
        sustituciones{i,2} = valores(i);
    end

    % Evaluar la Jacobiana simbólica con los valores numéricos
    J_eval = double(subs(J, sustituciones(:,1), sustituciones(:,2)));

    disp('--- Jacobiana evaluada numéricamente ---');
    disp(J_eval);
end
