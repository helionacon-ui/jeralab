clc;
clear;

disp('--- Calculadora de triángulos ---');
disp('¿Qué teorema deseas usar?');
disp('1. Teorema del seno');
disp('2. Teorema del coseno');
teorema = input('Selecciona una opción (1 o 2): ');

if teorema == 1
    disp('--- Usando teorema del seno ---');
    disp('¿Qué deseas calcular?');
    disp('1. Ángulo');
    disp('2. Lado');
    opcion = input('Selecciona una opción (1 o 2): ');
    
    if opcion == 1
        % Teorema del seno: calcular ángulo
        a = input('Introduce el primer lado (a): ');
        A_deg = input('Introduce el ángulo (en grados) opuesto al lado a: ');
        b = input('Introduce el segundo lado (b): ');
        
        A_rad = deg2rad(A_deg);
        sin_B = b * sin(A_rad) / a;
        
        if abs(sin_B) > 1
            disp('Error: los datos no forman un triángulo válido.');
        else
            B_rad = asin(sin_B);
            B_deg = rad2deg(B_rad);
            fprintf('El ángulo opuesto al lado %.4f es %.4f grados.\n', b, B_deg);
        end
        
    elseif opcion == 2
        % Teorema del seno: calcular lado
        a = input('Introduce el primer lado (a): ');
        A_deg = input('Introduce el ángulo (en grados) opuesto al lado a: ');
        B_deg = input('Introduce el ángulo (en grados) opuesto al lado que deseas calcular: ');
        
        A_rad = deg2rad(A_deg);
        B_rad = deg2rad(B_deg);
        
        b = a * sin(B_rad) / sin(A_rad);
        fprintf('El lado opuesto al ángulo %.2f grados es %.4f\n', B_deg, b);
    else
        disp('Opción inválida.');
    end

elseif teorema == 2
    disp('--- Usando teorema del coseno ---');
    disp('¿Qué deseas calcular?');
    disp('1. Ángulo');
    disp('2. Lado');
    opcion = input('Selecciona una opción (1 o 2): ');
    
    if opcion == 1
        % Teorema del coseno: calcular ángulo
        a = input('Introduce el primer lado (a): ');
        b = input('Introduce el segundo lado (b): ');
        c = input('Introduce el lado opuesto al ángulo (c): ');
        
        cos_theta = (a^2 + b^2 - c^2) / (2 * a * b);
        
        if abs(cos_theta) > 1
            disp('Error: los datos no forman un triángulo válido.');
        else
            theta_rad = acos(cos_theta);
            theta_deg = rad2deg(theta_rad);
            fprintf('El ángulo opuesto al lado %.4f es %.4f grados.\n', c, theta_deg);
        end
        
    elseif opcion == 2
        % Teorema del coseno: calcular lado
        a = input('Introduce el primer lado (a): ');
        b = input('Introduce el segundo lado (b): ');
        theta_deg = input('Introduce el ángulo entre ellos (en grados): ');
        
        theta_rad = deg2rad(theta_deg);
        c = sqrt(a^2 + b^2 - 2 * a * b * cos(theta_rad));
        fprintf('El lado opuesto al ángulo de %.2f grados es %.4f\n', theta_deg, c);
    else
        disp('Opción inválida.');
    end
else
    disp('Opción inválida. Debes seleccionar 1 o 2.');
end

