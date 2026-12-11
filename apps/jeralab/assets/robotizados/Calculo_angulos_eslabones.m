clc;
clear;

disp('=== BRAZO ROBÓTICO DE DOS ESLABONES ===');
fprintf('Introduce las longitudes L1 y L2, y la posición (X,Y) deseada.\n\n');

% Entradas
L1 = input('Introduce L1: ');
L2 = input('Introduce L2: ');
X = input('Introduce X: ');
Y = input('Introduce Y: ');

% Distancia al punto objetivo
D = sqrt(X^2 + Y^2);

% Verificar si es alcanzable
if D > (L1 + L2) || D < abs(L1 - L2)
    fprintf('\nEl punto (%.2f, %.2f) no es alcanzable.\n', X, Y);
else
    % ===============================
    % Calcular las dos posibles tita2
    % ===============================
    cos_tita2 = (X^2 + Y^2 - L1^2 - L2^2) / (2 * L1 * L2);
    cos_tita2 = max(-1, min(1, cos_tita2)); % limitar a [-1, 1]

    tita2_1 = acosd(cos_tita2);   % Solución codo abajo
    tita2_2 = -tita2_1;           % Solución codo arriba

    % =========================================
    % Calcular tita1 para cada tita2
    % =========================================

    % Solución 1: tita2 positiva
    k1_1 = L1 + L2 * cosd(tita2_1);
    k2_1 = L2 * sind(tita2_1);
    tita1_1 = atan2d(Y, X) - atan2d(k2_1, k1_1);

    % Solución 2: tita2 negativa
    k1_2 = L1 + L2 * cosd(tita2_2);
    k2_2 = L2 * sind(tita2_2);
    tita1_2 = atan2d(Y, X) - atan2d(k2_2, k1_2);

    % =========================================
    % Mostrar resultados
    % =========================================
    fprintf('\n=== RESULTADOS ===\n');

    fprintf('\nSolución 1 (codo abajo):\n');
    fprintf('Tita1 = %.2f grados\n', tita1_1);
    fprintf('Tita2 = %.2f grados\n', tita2_1);
    
    fprintf('\nSolución 2 (codo arriba)ºgrados:\n');
    fprintf('Tita1 = %.2f grados\n', tita1_2);
    fprintf('Tita2 = %.2f grados\n', tita2_2);
    
%radianes = deg2rad(grados);

    tita1_1r = deg2rad(tita1_1);
    tita2_1r = deg2rad(tita2_1);
    fprintf('\nSolución 1 (codo abajo)rad:\n');
    fprintf('Tita1 = %.2f grados\n', tita1_1r);
    fprintf('Tita2 = %.2f grados\n', tita2_1r);
    
    tita1_2r = deg2rad(tita1_2);
    tita2_2r = deg2rad(tita2_2);
    fprintf('\nSolución 2 (codo arriba)rad:\n');
    fprintf('Tita1 = %.2f grados\n', tita1_2r);
    fprintf('Tita2 = %.2f grados\n', tita2_2r);
end


  
  