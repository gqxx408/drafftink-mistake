#!/usr/bin/env bash
# 把当前 GitHub Actions checkout 的 commit 作为 tag 推送到 GitCode 镜像。
# SSH 优先（GITCODE_SSH_KEY），否则用 GITCODE_TOKEN 走 HTTPS。
# 不打印任何 token / 私钥内容。
set -euo pipefail

TAG="${TAG:-}"
COMMIT_SHA="${COMMIT_SHA:-}"
GITCODE_REPO_URL="${GITCODE_REPO_URL:-git@gitcode.com:gcw_NQzkwjK0/drafftink-mistakes.git}"
GITCODE_BRANCH="${GITCODE_BRANCH:-main}"
GITCODE_TOKEN="${GITCODE_TOKEN:-}"
GITCODE_SSH_KEY="${GITCODE_SSH_KEY:-}"
GITCODE_USER="${GITCODE_USER:-}"

if [ -z "$TAG" ] || [ -z "$COMMIT_SHA" ]; then
  echo "::error::TAG and COMMIT_SHA are required"
  exit 1
fi

git config user.name "github-actions[bot]"
git config user.email "41898282+github-actions[bot]@users.noreply.github.com"

if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
  git tag -d "$TAG" >/dev/null
fi
git tag "$TAG" "$COMMIT_SHA"

ssh_to_https() {
  local url="$1"
  case "$url" in
    git@*:*)
      local host="${url#git@}"
      host="${host%%:*}"
      local path="${url#*:}"
      printf 'https://%s/%s' "$host" "$path"
      ;;
    ssh://git@*)
      local rest="${url#ssh://git@}"
      local host="${rest%%/*}"
      local path="${rest#*/}"
      printf 'https://%s/%s' "$host" "$path"
      ;;
    *)
      printf '%s' "$url"
      ;;
  esac
}

if [ -n "$GITCODE_SSH_KEY" ]; then
  echo "Using GitCode SSH deploy key."
  mkdir -p "$HOME/.ssh"
  printf '%s\n' "$GITCODE_SSH_KEY" > "$HOME/.ssh/gitcode_deploy_key"
  chmod 600 "$HOME/.ssh/gitcode_deploy_key"
  ssh-keyscan -t ed25519,rsa gitcode.com >> "$HOME/.ssh/known_hosts" 2>/dev/null || true
  export GIT_SSH_COMMAND='ssh -i "$HOME/.ssh/gitcode_deploy_key" -IdentitiesOnly=yes -o StrictHostKeyChecking=yes'
  PUSH_URL="$GITCODE_REPO_URL"
else
  if [ -z "$GITCODE_TOKEN" ]; then
    echo "::error::Configure GITCODE_SSH_KEY or GITCODE_TOKEN for GitCode publishing."
    exit 1
  fi
  echo "Using GitCode HTTPS token."
  PUSH_URL="$(ssh_to_https "$GITCODE_REPO_URL")"
  if [ -z "$GITCODE_USER" ]; then
    local repo_path="${PUSH_URL#*://*/}"
    GITCODE_USER="${repo_path%%/*}"
  fi
  if [ -z "$GITCODE_USER" ]; then
    echo "::error::无法从 GITCODE_REPO_URL 解析 GitCode 用户名，请设置 GITCODE_USER。"
    exit 1
  fi
  AUTH_HEADER="Authorization: Basic $(printf '%s:%s' "$GITCODE_USER" "$GITCODE_TOKEN" | base64 -w0)"
  # GitCode 偶发会忽略 extraheader 并挑战用户名；用 askpass 兜底，且禁止交互式卡死。
  ASKPASS="$(mktemp)"
  trap 'rm -f "$ASKPASS"' EXIT
  cat > "$ASKPASS" <<'ASKPASS_EOF'
#!/usr/bin/env bash
case "$1" in
  *Username*|*username*) printf '%s\n' "$GITCODE_USER" ;;
  *Password*|*password*) printf '%s\n' "$GITCODE_TOKEN" ;;
  *) printf '' ;;
esac
ASKPASS_EOF
  chmod 700 "$ASKPASS"
  export GIT_ASKPASS="$ASKPASS"
  export GIT_TERMINAL_PROMPT=0
fi

echo "Pushing branch '$GITCODE_BRANCH' and tag '$TAG' to GitCode mirror."
if [ -n "${AUTH_HEADER:-}" ]; then
  git -c http.extraheader="$AUTH_HEADER" push "$PUSH_URL" \
    "HEAD:refs/heads/$GITCODE_BRANCH" \
    "refs/tags/$TAG:refs/tags/$TAG"
else
  git push "$PUSH_URL" \
    "HEAD:refs/heads/$GITCODE_BRANCH" \
    "refs/tags/$TAG:refs/tags/$TAG"
fi
