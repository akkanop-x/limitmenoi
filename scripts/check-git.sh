#!/usr/bin/env bash
# TokenMeNoi Git workflow checks (AGENTS.md §2).
# Usage: bash scripts/check-git.sh <branch-name> <base-ref> [head-ref]
#   e.g. bash scripts/check-git.sh "$(git branch --show-current)" main
# Checks:
#   - branch is not main/master and is named <type>/<short-kebab-description>
#   - every non-merge commit in <base-ref>..<head-ref> has a Conventional Commits subject
set -u
export LC_ALL=C

branch=${1:-}
base=${2:-main}
head=${3:-HEAD}
fail=0
report() { echo "FAIL [$1] $2"; fail=1; }

TYPES='feat|fix|docs|test|refactor|perf|bench|chore|ci|build|revert'

if [ -z "$branch" ]; then
  report branch "no branch name given"
elif [ "$branch" = "main" ] || [ "$branch" = "master" ]; then
  report branch "work must not happen directly on '$branch' (AGENTS.md §2.1)"
elif ! printf '%s' "$branch" | grep -qE "^(${TYPES})/[a-z0-9][a-z0-9._-]*$"; then
  report branch "'$branch' does not match <type>/<short-kebab-description> (AGENTS.md §2.1)"
fi

while IFS= read -r subject; do
  [ -z "$subject" ] && continue
  printf '%s' "$subject" | grep -qE "^(${TYPES})(\([a-z0-9._/-]+\))?!?: .+" \
    || report commit "'$subject' is not a Conventional Commits subject (AGENTS.md §2.2)"
done < <(git log --no-merges --format=%s "${base}..${head}" 2>/dev/null)

if [ "$fail" -eq 0 ]; then echo "check-git: OK"; else echo "check-git: FAILED"; fi
exit "$fail"
