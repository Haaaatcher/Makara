#!/usr/bin/env bash
# 同步工作区源码到 macOS 验证靶机（ssh config 别名 `makara-mac`）。
#
# 2026-12-10 起开发机迁到 Windows，方向与 sync-windows.sh 相反：本机改完
# 需要 macOS 侧验证时，本脚本一条命令完成打包、上传、解压与孤儿清理，
# 再按 AGENTS.md「本地验证」节的命令在靶机跑测试/clippy/构建。
#
# 同步语义：
# - 打包排除构建产物（target/node_modules/dist/gen）——靶机保留自己的
#   target/ 编译缓存与 npm 依赖，同步后增量编译，秒级到分钟级
# - 覆盖式解压 + **孤儿清理**（沿用 sync-windows.sh / clean-orphans.ps1
#   的机制）：打包时同时生成源码文件清单（manifest），靶机端照清单删除
#   「Mac 已删而本机残留」的源文件——清理自动完成，不依赖人工记忆
# - 旧方向（Mac → Windows）排除的 `._*` AppleDouble 与 .DS_Store 垃圾
#   保留在排除规则里：仓库自 macOS 迁入，工作区可能仍带着这类文件
# - 同步后若改过 ui/package.json / package-lock.json，靶机需重跑 npm ci
set -euo pipefail

HOST="makara-mac"
DEST="Projects"
TGZ="makara-sync.tgz"

# ssh/scp 直接用 PATH 里的客户端：登录钥匙只有 Ed25519，任何版本的
# OpenSSH 都认，不需要挑客户端版本，也不需要额外的算法选项
SSH_BIN="ssh"; SCP_BIN="scp"

ROOT="$(git rev-parse --show-toplevel)"
NAME="$(basename "$ROOT")"

# 源文件清单（与 tar 排除规则一致；target/node_modules/dist/gen 的目录
# 用 prune 整棵跳过，不进清单也不会被删）
(
  cd "$ROOT"
  find . -type d \( -name target -o -name node_modules -o -name dist -o -name gen \) -prune \
    -o -type f \
    ! -name '.write-probe' ! -name '._*' ! -name '.DS_Store' \
    -print \
    | sed 's|^\./||' | sort
) > "/tmp/makara-manifest.txt"

tar czf "/tmp/$TGZ" \
  --exclude='target' \
  --exclude='node_modules' \
  --exclude='dist' \
  --exclude='gen' \
  --exclude='.write-probe' \
  --exclude='._*' \
  --exclude='.DS_Store' \
  -C "$(dirname "$ROOT")" "$NAME"

"$SSH_BIN" -o BatchMode=yes "$HOST" "mkdir -p '$DEST'"
"$SCP_BIN" -o BatchMode=yes "/tmp/$TGZ" "$HOST:$DEST/$TGZ"
"$SCP_BIN" -o BatchMode=yes "/tmp/makara-manifest.txt" "$HOST:$DEST/$NAME/manifest.txt"

"$SSH_BIN" -o BatchMode=yes "$HOST" "tar -xzf '$DEST/$TGZ' -C '$DEST' && rm -f '$DEST/$TGZ'"

# 靶机端孤儿清理：脚本经 stdin 送到远端 bash（macOS 自带 bash 3.2，
# 只用它支持的语法），仓库根路径作为参数传入，避免多层引号转义
"$SSH_BIN" -o BatchMode=yes "$HOST" bash -s -- "$DEST/$NAME" <<'REMOTE'
set -euo pipefail
root="$1"
manifest="$root/manifest.txt"
if [ ! -f "$manifest" ]; then
  echo "SKIP: manifest.txt missing; orphan cleanup skipped"
  exit 0
fi
# comm -23：只在「靶机现有文件」里、不在清单里的行 = 孤儿。
# 现有文件清单经 stdin 进 comm，不用进程替换嵌在命令替换里
# （该写法 bash 解析报错）
manifest_sorted="$(mktemp)"
LC_ALL=C sort "$manifest" > "$manifest_sorted"
orphans="$(
  cd "$root" && find . -type d \( -name target -o -name node_modules -o -name dist -o -name gen \) -prune \
    -o -type f ! -name '._*' ! -name '.DS_Store' -print \
    | sed 's|^\./||' | LC_ALL=C sort | comm -23 - "$manifest_sorted"
)"
count=0
if [ -n "$orphans" ]; then
  count="$(printf '%s\n' "$orphans" | wc -l | tr -d ' ')"
  while IFS= read -r rel; do
    rm -f -- "$root/$rel"
  done <<< "$orphans"
fi
rm -f "$manifest" "$manifest_sorted"
echo "orphan cleanup done: removed $count"
REMOTE

echo "✔ 已同步 $NAME → $HOST:~/$DEST/$NAME"
echo "  靶机验证：ssh $HOST 后按 AGENTS.md「本地验证」节跑 test/clippy/构建"
