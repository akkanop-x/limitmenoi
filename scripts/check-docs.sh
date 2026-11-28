#!/usr/bin/env bash
# TokenMeNoi documentation checks.
# Usage: bash scripts/check-docs.sh        (exit 0 = all checks pass)
#
# Enforces the documentation rules in AGENTS.md:
#   - every required doc exists
#   - status banner, "## Open Questions" and "## Traceability" present in every doc
#   - no fabricated percentages / resource figures
#   - no premature commitments on decisions README.md leaves open
#   - no broken relative Markdown links
set -u
export LC_ALL=C
cd "$(dirname "$0")/.." || exit 2

fail=0
report() { echo "FAIL [$1] $2"; fail=1; }

BANNER='Status: Design specification — Planning / Pre-development'
# Contributor guides (docs/contributing/) describe tooling that exists today,
# so they use their own banner and cite sources instead of README traceability.
GUIDE_BANNER='Status: Contributor guide'

REQUIRED=(
  docs/README.md
  docs/roadmap.md
  docs/architecture/README.md
  docs/architecture/overview.md
  docs/architecture/open-questions.md
  docs/architecture/workspace-and-crates.md
  docs/architecture/configuration.md
  docs/architecture/security-and-privacy.md
  docs/architecture/subsystems/core.md
  docs/architecture/subsystems/context-engine.md
  docs/architecture/subsystems/output-engine.md
  docs/architecture/subsystems/token-estimator.md
  docs/architecture/subsystems/deduplication-engine.md
  docs/architecture/subsystems/rule-engine.md
  docs/architecture/subsystems/policy-engine.md
  docs/architecture/subsystems/session-manager.md
  docs/architecture/subsystems/analytics-engine.md
  docs/integrations/README.md
  docs/integrations/adapter-interface.md
  docs/integrations/communication-protocol.md
  docs/integrations/opencode.md
  docs/integrations/claude-code.md
  docs/integrations/codex-cli.md
  docs/integrations/custom-adapters.md
  docs/benchmarks/README.md
  docs/benchmarks/methodology.md
  docs/benchmarks/datasets.md
  docs/benchmarks/metrics.md
  docs/contributing/ai-agents.md
)

for f in "${REQUIRED[@]}"; do
  [ -f "$f" ] || report missing "$f"
done

mapfile -t DOCS < <(find docs -name '*.md' -not -path 'docs/superpowers/*' 2>/dev/null | sort)

for f in "${DOCS[@]}"; do
  case "$f" in
    docs/contributing/*)
      grep -qF "$GUIDE_BANNER" "$f" || report banner "$f"
      grep -q '^## Sources' "$f"     || report sources "$f"
      ;;
    *)
      grep -qF "$BANNER" "$f"          || report banner "$f"
      grep -q '^## Open Questions' "$f" || report open-questions "$f"
      grep -q '^## Traceability' "$f"   || report traceability "$f"
      ;;
  esac

  if out=$(grep -nE '[0-9]+(\.[0-9]+)? ?%|\b[0-9]+ ?(ms|MB|KB|GB)\b' "$f"); then
    while IFS= read -r l; do report figure "$f:$l"; done <<<"$out"
  fi
  if out=$(grep -niE 'guarantee[sd]? (a |an )?(reduction|saving)|benchmarks? show|reduces tokens by|(sqlx|rusqlite) (is|was|has been) chosen' "$f"); then
    while IFS= read -r l; do report commitment "$f:$l"; done <<<"$out"
  fi
done

# Broken relative links in docs/ and root agent files.
for f in "${DOCS[@]}" AGENTS.md CLAUDE.md; do
  [ -f "$f" ] || continue
  d=$(dirname "$f")
  while IFS= read -r l; do
    [ -z "$l" ] && continue
    [ -e "$d/$l" ] || report link "$f -> $l"
  done < <(grep -oE '\]\([^)#: ]+\.md' "$f" | sed -E 's/^\]\(//')
done

if [ "$fail" -eq 0 ]; then
  echo "check-docs: OK (${#DOCS[@]} docs checked)"
else
  echo "check-docs: FAILED"
fi
exit "$fail"
