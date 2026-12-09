<script lang="ts">
  import { bulkSurvey, queueBulk, type BulkTool, type GameCard } from "../lib/api";
  import { eaxUnifiedTable, soundLogTable, vcrunTable } from "../lib/strings";
  import BulkTable, { type BulkRow, type BulkText } from "./BulkTable.svelte";

  let { tool, cards }: { tool: BulkTool; cards: GameCard[] } = $props();

  const texts: Record<BulkTool, BulkText> = {
    vcrun: vcrunTable,
    eax_unified: eaxUnifiedTable,
    sound_log: soundLogTable,
  };

  async function load(): Promise<BulkRow[]> {
    const found = await bulkSurvey(tool);
    return found.map((g) => ({ key: g.key, state: g.state, why: g.why, level: g.level, levels: g.levels, logBytes: g.log_bytes }));
  }
</script>

<BulkTable {cards} text={texts[tool]} {load} queue={(key, action, level) => queueBulk(tool, action, key, level)} />
