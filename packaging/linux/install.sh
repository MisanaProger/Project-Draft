#!/bin/sh
# Установка Project Draft для текущего пользователя (без прав администратора):
# программа — в ~/.local/bin, значок и ярлык — в меню приложений.
# Удаление: sh install.sh --uninstall
set -e
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps"
if [ "$1" = "--uninstall" ]; then
    rm -f "$bin/project-draft" "$apps/project-draft.desktop" "$icons/project-draft.png"
    echo "Project Draft удалён."
    exit 0
fi
mkdir -p "$bin" "$apps" "$icons"
install -m 755 "$here/project-draft" "$bin/project-draft"
install -m 644 "$here/project-draft.png" "$icons/project-draft.png"
sed "s|^Exec=project-draft|Exec=$bin/project-draft|" "$here/project-draft.desktop" > "$apps/project-draft.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" >/dev/null 2>&1 || true
echo "Project Draft установлен: $bin/project-draft (ярлык — в меню приложений)."
