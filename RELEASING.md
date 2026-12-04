# Guía de Publicación de Versiones (Release Playbook)

Esta guía resume el proceso estándar y automatizado para publicar nuevas versiones de **P2P Ledger** en GitHub Releases (instaladores de Windows y Linux + auto-actualizaciones firmadas).

---

## 1. Verificación única en GitHub (solo la primera vez)

Antes de lanzar tu primera versión, confirma en tu repositorio de GitHub:

1. Ve a **Settings → Secrets and variables → Actions**.
2. Verifica que existan estos *Repository secrets*:
   - `TAURI_SIGNING_PRIVATE_KEY`: clave privada minisign correspondiente a la `pubkey` en [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json).
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: contraseña de la clave (déjala vacía o configurada según cómo creaste el par de claves).
3. El repositorio debe ser **público** si quieres que tus amigos descarguen instaladores y reciban auto-actualizaciones sin autenticarse en GitHub.
4. *(Opcional recomendado)* Activa la página de descarga limpia en **Settings → Pages**:
   - **Source:** *Deploy from a branch*
   - **Branch:** `main` y carpeta `/docs`
   - Esto publicará `https://marcossglr.github.io/P2P-ledger/` con detección automática de sistema operativo y enlace directo al último release.

---

## 2. Convención de versiones (SemVer)

- **Alpha (pruebas cerradas con amigos):** `0.1.0-alpha.1`, `0.1.0-alpha.2`, `0.1.0-alpha.3`...
- **Beta (uso diario estable, puliendo detalles):** `0.2.0-beta.1`, `0.2.0-beta.2`...
- **Estable:** `1.0.0`, `1.0.1` (correcciones), `1.1.0` (nuevas funciones).

> **Importante sobre Pre-release en GitHub:**  
> El auto-actualizador de Tauri consulta `/releases/latest/download/latest.json`. GitHub **ignora** los releases marcados como *Pre-release* en esa ruta. Por eso el workflow publica con `prerelease: false` e indica la etapa directamente en la versión (`v0.1.0-alpha.1`). Así tus amigos reciben actualizaciones automáticas desde la app incluso en fase Alpha.

---

## 3. Paso a paso para sacar una nueva versión

### Paso 1: Verifica que todo esté limpio y pasando pruebas
Asegúrate de estar en la rama `main`, sin cambios sin commitear, y ejecuta las pruebas locales:

```bash
git status
./run.sh test
```

### Paso 2: Actualiza la versión y sube el tag
Ejecuta el script de versionado con la nueva versión (sin `v`):

```bash
./scripts/bump_version.sh 0.1.0-alpha.1 --push
```

Esto hará automáticamente:
1. Sincroniza la versión en `package.json`, `package-lock.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` y `src-tauri/Cargo.lock`.
2. Crea el commit `chore(release): bump version to 0.1.0-alpha.1` y el tag `v0.1.0-alpha.1`.
3. Sube ambos a GitHub, disparando automáticamente el workflow **Multiplatform Release (Windows & Linux)**.

### Paso 3: Revisa la compilación y publica el borrador
1. Entra a la pestaña **Actions** en GitHub y espera a que terminen en verde:
   - `Validar versiones y preparar borrador`
   - `Compilar para Linux (.rpm / .deb / .AppImage)`
   - `Compilar para Windows (.exe)`
   - `Generar y validar latest.json multiplataforma`
2. Ve a la pestaña **Releases** en GitHub. Verás un **Draft (Borrador)** titulado `P2P Ledger v0.1.0-alpha.1` con todos los instaladores y el archivo `latest.json` ya adjuntos.
3. Haz clic en **Edit (lápiz)** en el borrador:
   - Reemplaza la sección `## Novedades en esta versión` con 3–5 viñetas claras para tus usuarios.
   - Verifica que estén los instaladores de Windows (`.exe`) y Linux (`.AppImage` / `.deb` / `.rpm`) y `latest.json`.
   - Deja **desmarcada** la casilla *"Set as a pre-release"* para que funcione el auto-actualizador.
   - Deja **marcada** la casilla *"Set as the latest release"*.
4. Haz clic en **Publish release**.

¡Listo! Desde ese momento el enlace de descarga está disponible y quienes ya tienen la app instalada verán la actualización disponible en **Configuración → Acerca de y Actualizaciones**.
