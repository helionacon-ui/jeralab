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

% Definir transformaciones homogéneas elementales
R = @(eje, theta) ...
    (eje == 'x') * [ ...
        1 0 0 0; ...
        0 cos(theta) -sin(theta) 0; ...
        0 sin(theta) cos(theta) 0; ...
        0 0 0 1] ...
    + (eje == 'y') * [ ...
        cos(theta) 0 sin(theta) 0; ...
        0 1 0 0; ...
        -sin(theta) 0 cos(theta) 0; ...
        0 0 0 1] ...
    + (eje == 'z') * [ ...
        cos(theta) -sin(theta) 0 0; ...
        sin(theta) cos(theta) 0 0; ...
        0 0 1 0; ...
        0 0 0 1];

T = @(eje, d) ...
    (eje == 'x') * [ ...
        1 0 0 d; ...
        0 1 0 0; ...
        0 0 1 0; ...
        0 0 0 1] ...
    + (eje == 'y') * [ ...
        1 0 0 0; ...
        0 1 0 d; ...
        0 0 1 0; ...
        0 0 0 1] ...
    + (eje == 'z') * [ ...
        1 0 0 0; ...
        0 1 0 0; ...
        0 0 1 d; ...
        0 0 0 1];

% Separar en factores
factores = split(cadena, '*');

% Inicializar matriz identidad
A_final = eye(4);

% Contadores
n_rot = 0;
n_tras = 0;

% Procesar cada factor
for i = 1:length(factores)
    factor = strtrim(factores{i});
    
    % Buscar ROTACION general
    token_rot = regexp(factor, 'R\((\w),([^)]+)\)', 'tokens');
    if ~isempty(token_rot)
        eje = char(token_rot{1}{1});
        angulo = str2sym(token_rot{1}{2});

        % Validar eje
        if ~ismember(eje, ['x','y','z'])
            error(['❌ Eje de rotación inválido: ' eje '. Solo se aceptan x, y, z.']);
        end

        A_anterior = A_final;
        R_actual = R(eje, angulo);
        A_final = A_anterior * R_actual;

        fprintf('✔️  Aplicado R(%s, %s)\n', eje, char(angulo));
        fprintf('➡️  Multiplicación:\n');
        disp(A_anterior);
        fprintf('*\n');
        disp(R_actual);
        fprintf('=\n');
        disp(A_final);
        n_rot = n_rot + 1;
        continue
    end

    % Buscar TRASLACION general
    token_tras = regexp(factor, 'T\((\w),([^)]+)\)', 'tokens');
    if ~isempty(token_tras)
        eje = char(token_tras{1}{1});
        distancia = str2sym(token_tras{1}{2});

        % Validar eje
        if ~ismember(eje, ['x','y','z'])
            error(['❌ Eje de traslación inválido: ' eje '. Solo se aceptan x, y, z.']);
        end

        A_anterior = A_final;
        T_actual = T(eje, distancia);
        A_final = A_anterior * T_actual;

        fprintf('✔️  Aplicado T(%s, %s)\n', eje, char(distancia));
        fprintf('➡️  Multiplicación:\n');
        disp(A_anterior);
        fprintf('*\n');
        disp(T_actual);
        fprintf('=\n');
        disp(A_final);
        n_tras = n_tras + 1;
        continue
    end

    % Si no encaja en nada conocido
    error(['❌ Factor no reconocido: ' factor])
end

% Simplificar
A_final = simplify(A_final);

% Sustituciones automáticas para abreviaturas
reemplazos = {
    sin(t1),    sym('s1');
    cos(t1),    sym('c1');
    sin(t2),    sym('s2');
    cos(t2),    sym('c2');
    sin(t3),    sym('s3');
    cos(t3),    sym('c3');
    sin(t4),    sym('s4');
    cos(t4),    sym('c4');
    sin(t1 + t2), sym('s12');
    cos(t1 + t2), sym('c12');
    sin(t1 + t3 ), sym('s13');
    cos(t1 + t3 ), sym('c13');
    sin(t1 + t4 ), sym('s14');
    cos(t1 + t4 ), sym('c14');
    sin(t2 + t3 ), sym('s23');
    cos(t2 + t3 ), sym('c23');
    sin(t2 + t4 ), sym('s24');
    cos(t2 + t4 ), sym('c24');
    sin(t1 + t2 + t3), sym('s123');
    cos(t1 + t2 + t3), sym('c123');
    sin(t1 + t2 + t4), sym('s124');
    cos(t1 + t2 + t4), sym('c124');
    sin(t1 + t2 + t3 + t4), sym('s1234');
    cos(t1 + t2 + t3 + t4), sym('c1234');
};

for k = 1:size(reemplazos, 1)
    A_final = subs(A_final, reemplazos{k, 1}, reemplazos{k, 2});
end

% Mostrar resultados
fprintf('\n✅ Resultado final:\n');
disp(A_final)
fprintf('✅ Número de rotaciones: %d\n', n_rot);
fprintf('✅ Número de traslaciones: %d\n', n_tras);
