#!/usr/bin/env bash

# ==============================================================================
# Script de sincronización y release de versiones para P2P Ledger
# Uso:
#   ./scripts/bump_version.sh 0.1.0-alpha.1
#   ./scripts/bump_version.sh 0.1.0-alpha.1 --push
# ==============================================================================

set -eo pipefail

GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m' # No Color

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

NEW_VERSION="${1:-}"
FLAG_PUSH="${2:-}"

if [ -z "$NEW_VERSION" ]; then
    echo -e "${RED}Error: Debes especificar el número de versión.${NC}"
    echo "Uso:"
    echo "  ./scripts/bump_version.sh <version> [--push]"
    echo "Ejemplo:"
    echo "  ./scripts/bump_version.sh 0.1.0-alpha.1"
    exit 1
fi

# Limpiar posible prefijo 'v' si el usuario lo incluye
NEW_VERSION="${NEW_VERSION#v}"
TAG_NAME="v${NEW_VERSION}"

# Validar formato SemVer (ej. 0.1.0, 0.1.0-alpha.1, 0.2.0-beta.2)
if ! [[ "$NEW_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9]+(\.[a-zA-Z0-9]+)*)?$ ]]; then
    echo -e "${RED}Error: El formato de versión '$NEW_VERSION' no es SemVer válido (ej. 0.1.0-alpha.1 o 0.2.0).${NC}"
    exit 1
fi

cd "$PROJECT_ROOT"

# Verificar que el árbol de trabajo esté limpio para evitar mezclar cambios sin commitear
if [ -n "$(git status --porcelain)" ]; then
    echo -e "${RED}Error: Tienes cambios sin commitear en el repositorio.${NC}"
    echo "Haz commit o stash de tus cambios antes de crear un release."
    exit 1
fi

# Verificar que el tag no exista ya
if git rev-parse "$TAG_NAME" >/dev/null 2>&1; then
    echo -e "${RED}Error: El tag '${TAG_NAME}' ya existe localmente.${NC}"
    exit 1
fi

CURRENT_BRANCH="$(git rev-parse --abbrev-ref HEAD)"
if [ "$CURRENT_BRANCH" != "main" ]; then
    echo -e "${YELLOW}Aviso: Estás en la rama '${CURRENT_BRANCH}' (no en 'main').${NC}"
fi

echo -e "${BLUE}==> Sincronizando versión a ${GREEN}${NEW_VERSION}${NC}..."
python3 "$PROJECT_ROOT/scripts/bump_version.py" "$NEW_VERSION"

# Sincronizar src-tauri/Cargo.lock si cargo está disponible
if command -v cargo >/dev/null 2>&1 && [ -f "$PROJECT_ROOT/src-tauri/Cargo.lock" ]; then
    echo -e "${BLUE}==> Actualizando src-tauri/Cargo.lock...${NC}"
    (cd "$PROJECT_ROOT/src-tauri" && cargo update -p p2p-ledger --offline >/dev/null 2>&1 || true)
fi

echo ""
echo -e "${BLUE}==> Creando commit y tag git ${TAG_NAME}...${NC}"

FILES_TO_ADD=(
    "package.json"
    "src-tauri/tauri.conf.json"
    "src-tauri/Cargo.toml"
)
[ -f "$PROJECT_ROOT/package-lock.json" ] && FILES_TO_ADD+=("package-lock.json")
[ -f "$PROJECT_ROOT/src-tauri/Cargo.lock" ] && FILES_TO_ADD+=("src-tauri/Cargo.lock")

git add "${FILES_TO_ADD[@]}"
git commit -m "chore(release): bump version to ${NEW_VERSION}"
git tag -a "$TAG_NAME" -m "Release ${TAG_NAME}"

echo -e "${GREEN}✓ Commit y tag ${TAG_NAME} creados localmente con éxito.${NC}"

if [ "$FLAG_PUSH" == "--push" ]; then
    echo -e "${BLUE}==> Subiendo rama '${CURRENT_BRANCH}' y tag '${TAG_NAME}' a GitHub...${NC}"
    git push origin "$CURRENT_BRANCH"
    git push origin "$TAG_NAME"
    echo -e "${GREEN}✓ Tag ${TAG_NAME} subido. GitHub Actions generará el borrador del release en unos minutos.${NC}"
else
    echo ""
    echo -e "${YELLOW}Para publicar el borrador del release en GitHub ejecuta:${NC}"
    echo "  git push origin ${CURRENT_BRANCH} && git push origin ${TAG_NAME}"
fi
