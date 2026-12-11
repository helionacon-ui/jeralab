clear; clc;
fprintf('-------------------------------------------------\n');
fprintf('CÁLCULO DE MATRIZ HOMOGÉNEA A PARTIR DE UNA CADENA\n');
fprintf('-------------------------------------------------\n');
fprintf('Formato ejemplo:\n');
fprintf('  R(x,t1)*T(y,l1)*R(y,-t2)*T(x,-l2)\n');
fprintf('  o más complejo:\n');
fprintf('  R(y,t1)*R(z,-t2)*T(y,l1)*T(x,d3)*R(z,-t4)*T(y,-a)\n');
fprintf('-------------------------------------------------\n\n');

% Pedir cadena al usuario
cadena = input('Introduce la cadena de transformaciones: ', 's');
fprintf('\nProcesando la cadena...\n\n');

% Definir variables simbólicas
syms t1 t2 t3 t4 l1 l2 l3 d3 a real
parametros_simbolicos = [t1 t2 t3 t4 l1 l2 l3 d3 a];

% Definir transformaciones homogéneas elementales
R = @(eje, theta) ...
    (eje == 'x') * [1 0 0 0; 0 cos(theta) -sin(theta) 0; 0 sin(theta) cos(theta) 0; 0 0 0 1] + ...
    (eje == 'y') * [cos(theta) 0 sin(theta) 0; 0 1 0 0; -sin(theta) 0 cos(theta) 0; 0 0 0 1] + ...
    (eje == 'z') * [cos(theta) -sin(theta) 0 0; sin(theta) cos(theta) 0 0; 0 0 1 0; 0 0 0 1];

T = @(eje, d) ...
    (eje == 'x') * [1 0 0 d; 0 1 0 0; 0 0 1 0; 0 0 0 1] + ...
    (eje == 'y') * [1 0 0 0; 0 1 0 d; 0 0 1 0; 0 0 0 1] + ...
    (eje == 'z') * [1 0 0 0; 0 1 0 0; 0 0 1 d; 0 0 0 1];

% Separar en factores
factores = split(cadena, '*');

% Inicializar matriz identidad
A_final = eye(4);
A_final_symbolic = eye(4);
factores_guardados = {};

% Contadores
n_rot = 0;
n_tras = 0;

% Procesar cada factor
for i = 1:length(factores)
    factor = strtrim(factores{i});
    
    % Buscar ROTACION
    token_rot = regexp(factor, 'R\((\w),([^)]+)\)', 'tokens');
    if ~isempty(token_rot)
        eje = char(token_rot{1}{1});
        angulo = str2sym(token_rot{1}{2});

        if ~ismember(eje, ['x','y','z'])
            error(['❌ Eje de rotación inválido: ' eje '. Solo se aceptan x, y, z.']);
        end

        R_actual = R(eje, angulo);
        A_final_symbolic = A_final_symbolic * R_actual;
        factores_guardados{end+1} = R_actual;
        n_rot = n_rot + 1;
        continue
    end

    % Buscar TRASLACION
    token_tras = regexp(factor, 'T\((\w),([^)]+)\)', 'tokens');
    if ~isempty(token_tras)
        eje = char(token_tras{1}{1});
        distancia = str2sym(token_tras{1}{2});

        if ~ismember(eje, ['x','y','z'])
            error(['❌ Eje de traslación inválido: ' eje '. Solo se aceptan x, y, z.']);
        end

        T_actual = T(eje, distancia);
        A_final_symbolic = A_final_symbolic * T_actual;
        factores_guardados{end+1} = T_actual;
        n_tras = n_tras + 1;
        continue
    end

    error(['❌ Factor no reconocido: ' factor])
end

% Simplificar matriz simbólica completa
A_final_symbolic = simplify(A_final_symbolic);

fprintf('\n✅ Matriz homogénea simbólica (con variables):\n');
disp(A_final_symbolic)

fprintf('\n✅ Número de rotaciones: %d\n', n_rot);
fprintf('✅ Número de traslaciones: %d\n', n_tras);

% ---------------------------
% Evaluación Numérica
% ---------------------------
fprintf('\n-------------------------------------------------\n');
fprintf('EVALUACIÓN NUMÉRICA DE LA MATRIZ HOMOGÉNEA\n');
fprintf('-------------------------------------------------\n');
resp = input('¿Quieres evaluar la matriz con valores numéricos? (s/n): ', 's');

if lower(resp) == 's'
    fprintf('\n✅ Vamos a pedir los valores de los parámetros usados.\n');

    fprintf('Indica la unidad de los ángulos:\n');
    fprintf('  1 = grados\n');
    fprintf('  2 = radianes\n');
    opcion_unidad = input('Elige (1/2): ');

    usar_grados = (opcion_unidad == 1);

    % Obtener lista de símbolos usados
    simbolos_usados = symvar(A_final_symbolic);

    valores_numericos = sym(zeros(size(simbolos_usados)));

    for i = 1:length(simbolos_usados)
        prompt = sprintf('  %s = ', char(simbolos_usados(i)));
        val = input(prompt);

        if usar_grados && startsWith(char(simbolos_usados(i)), 't')
            val = deg2rad(val);
        end

        valores_numericos(i) = val;
    end

    % Mostrar cada paso evaluado
    fprintf('\n✅ Mostrando cada paso con evaluación numérica:\n');
    A_eval = eye(4);
    for i = 1:length(factores_guardados)
        factor_simbolico = factores_guardados{i};
        factor_numerico = subs(factor_simbolico, simbolos_usados, valores_numericos);
        factor_numerico = vpa(factor_numerico, 6);
        fprintf('\n➡️  Paso %d:\n', i);
        disp(factor_numerico);
        A_eval = A_eval * factor_numerico;
        fprintf('🔁 Acumulado hasta ahora:\n');
        disp(A_eval);
    end

    fprintf('\n✅ MATRIZ FINAL EVALUADA:\n');
    disp(A_eval);
end



