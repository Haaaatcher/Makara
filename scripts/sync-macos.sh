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

# 客户端固定用 OpenSSH 10.x：ssh config 里 makara-mac 首选后量子混合钥匙
# （mldsa44-ed25519），Git Bash 自带的 OpenSSH 9.9 不认该类型；未装 10.x
# 时退回 PATH 里的 ssh，届时走 Ed25519 回退钥匙
PQ_SSH="/c/Program Files/OpenSSH/ssh.exe"
PQ_SCP="/c/Program Files/OpenSSH/scp.exe"
SSH_BIN="$PQ_SSH"; SCP_BIN="$PQ_SCP"; PQ_OPTS=()
if [ ! -x "$SSH_BIN" ] || [ ! -x "$SCP_BIN" ]; then
  SSH_BIN="ssh"; SCP_BIN="scp"
else
  # 10.x 客户端支持但默认不主动提议后量子签名算法，须显式加入。
  # 只能走命令行：写进 ~/.ssh/config 会让 9.x 客户端报 Bad key types 退出
  PQ_OPTS=(-o "PubkeyAcceptedAlgorithms=+ssh-mldsa44-ed25519@openssh.com")
fi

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

"$SSH_BIN" "${PQ_OPTS[@]}" -o BatchMode=yes "$HOST" "mkdir -p '$DEST'"
"$SCP_BIN" "${PQ_OPTS[@]}" -o BatchMode=yes "/tmp/$TGZ" "$HOST:$DEST/$TGZ"
"$SCP_BIN" "${PQ_OPTS[@]}" -o BatchMode=yes "/tmp/makara-manifest.txt" "$HOST:$DEST/$NAME/manifest.txt"

"$SSH_BIN" "${PQ_OPTS[@]}" -o BatchMode=yes "$HOST" "tar -xzf '$DEST/$TGZ' -C '$DEST' && rm -f '$DEST/$TGZ'"

# 靶机端孤儿清理：脚本经 stdin 送到远端 bash（macOS 自带 bash 3.2，
# 只用它支持的语法），仓库根路径作为参数传入，避免多层引号转义
"$SSH_BIN" "${PQ_OPTS[@]}" -o BatchMode=yes "$HOST" bash -s -- "$DEST/$NAME" <<'REMOTE'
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
