# Reads the instructions bench's JSON output (`cargo bench -p lanista_core --bench
# instructions -- --baseline=base --output-format=json`, slurped with `jq -s`) and writes,
# with `--arg mode table`, the job summary's table of instructions per bench, base against
# pull request, or, with `--arg mode warnings`, one GitHub annotation per bench over
# `--argjson threshold` percent more instructions. Used by the `instructions` job of ci.yml.

def ir: .profiles[0].data.total.metrics.Ir;
# The change in percent, null without a base to compare with.
def pct: .change.diff_pct // null | if . == null then null else (tonumber? // .) end;
def rounded: . * 100 | round / 100;

if $mode == "table" then
  "| Bench | Base | Pull request | Change |",
  "|---|--:|--:|--:|",
  (.[] | ir as $ir | ($ir | pct) as $p
    | "| `\(.function_name)` \(.id) | \($ir.values.old // "–") | \($ir.values.new) | \(
        if $p == null then "–"
        elif ($p | type) == "number" then "\(if $p > 0 then "+" else "" end)\($p | rounded) %"
        else $p end) |")
else
  .[] | ir as $ir | ($ir | pct) as $p
  | select(($p | type) == "number" and $p > $threshold)
  | "::warning file=crates/lanista_core/benches/instructions.rs::\(.function_name) \(.id): +\($p | rounded) % instructions (\($ir.values.old) to \($ir.values.new))"
end
