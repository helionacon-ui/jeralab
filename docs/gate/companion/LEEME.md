# Ver la contraseña de JeraMath (web) en un repo privado

La web de JeraMath (`helionacon-ui.github.io/jeralab`) está protegida por una contraseña que
**cambia cada 30 días**. La web solo lleva el *hash* de la contraseña, nunca la contraseña, así
que el público no la puede leer. Para poder **consultarla tú en GitHub**, usa este repo privado.

## Montaje (una sola vez)

1. **Elige una semilla secreta** (una frase larga, p. ej. `mi-frase-secreta-jeramath-2026`).
   Es la clave maestra: cualquiera que la tenga puede calcular las contraseñas. No la compartas.

2. **En el repo público `jeralab`**: Settings → Secrets and variables → Actions → New
   repository secret → nombre `GATE_SEED`, valor = tu semilla. (Esto hace que la web empiece a
   rotar con *tu* semilla; hasta entonces usa la contraseña de arranque.)

3. **Crea un repo NUEVO y PRIVADO** (por ejemplo `jeralab-clave`). Dentro:
   - Sube `gen_clave.py` (está en esta carpeta).
   - Sube `clave.yml` a `.github/workflows/clave.yml`.
   - Settings → Secrets and variables → Actions → New repository secret → nombre `GATE_SEED`,
     **la misma semilla** que pusiste en el repo público.

4. En la pestaña **Actions** de ese repo privado, abre el flujo **Clave** y pulsa
   **Run workflow** una vez. A partir de ahí se actualiza solo cada día.

## Para consultar la contraseña

Abre **`CLAVE-ACTUAL.md`** en el repo privado `jeralab-clave`. Ahí verás la contraseña actual y
cuándo cambia. Cópiala y dásela a quien quieras que entre; cuando rote, la antigua deja de valer.

> Mantén `jeralab-clave` **privado**. Si lo haces público, la contraseña quedaría a la vista.
