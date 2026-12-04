# Guía de Contribución

¡Gracias por tu interés en contribuir a **P2P Ledger**! Este es un proyecto de código abierto bajo licencia **GPLv3**, diseñado como un terminal financiero y de conciliación desktop-first construido con **Tauri v2 (Rust)** y **React**.

---

## 🛠️ Cómo Empezar

1. **Haz un Fork** del repositorio en GitHub.
2. **Clona tu fork** localmente:
   ```bash
   git clone https://github.com/TU_USUARIO/P2P-ledger.git
   cd P2P-ledger
   ```
3. **Inicia el entorno de desarrollo:**
   ```bash
   ./run.sh
   ```
   Esto levantará el frontend con Vite HMR (`http://localhost:5173`) junto con la ventana nativa de escritorio y el backend IPC en Rust.

---

## 🧪 Ejecutar Pruebas Automatizadas

Antes de proponer cualquier cambio o enviar un Pull Request, asegúrate de que la suite completa de pruebas pase con éxito:

```bash
./run.sh test
```

Esto ejecutará:
* **Pruebas de Backend (`cargo test` en Rust):** conciliación, inventario bancario, analítica y base de datos SQLite.
* **Pruebas de Frontend (`Vitest`):** métricas operativas, estados de órdenes, formateadores numéricos y componentes UI.

---

## 🎨 Estándares de Diseño y UI

Consulta [`AGENTS.md`](./AGENTS.md) para las reglas completas de interfaz. En resumen:

* **Filosofía Desktop-First:** Diseñado como terminal financiero sobrio y de alta densidad para escritorio (sin scrollbars horizontales forzadas en toolbars).
* **Componentes UI centralizados:** Todo formulario, botón, modal o badge debe consumir los primitivos de [`src/components/ui/`](./src/components/ui/index.js) (`Button`, `Input`, `Select`, `Badge`, `Card`, `Modal`).
* **Tipografía unificada:** Se utiliza exclusivamente **Inter** en toda la aplicación, con alineación numérica tabular (`tabular-nums`) para montos, precios, tasas y órdenes.

---

## 📬 Envío de Pull Requests (PRs)

1. Crea una rama descriptiva para tu cambio:
   ```bash
   git checkout -b feat/nuevo-banco-conciliador
   # o
   git checkout -b fix/calculo-tasa-promedio
   ```
2. Realiza commits claros siguiendo la convención [Conventional Commits](https://www.conventionalcommits.org/):
   * `feat: ...` para nuevas funcionalidades.
   * `fix: ...` para corrección de bugs.
   * `docs: ...` para documentación.
   * `test: ...` para adición de pruebas.
3. Asegúrate de que `./run.sh test` pase al 100%.
4. Envía tu Pull Request contra la rama `main`.
