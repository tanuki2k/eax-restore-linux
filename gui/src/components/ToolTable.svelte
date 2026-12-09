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
</script>

<BulkTable
  {cards}
  text={texts[tool]}
  load={async (): Promise<BulkRow[]> => await bulkSurvey(tool)}
  queue={(key, action) => queueBulk(tool, action, key)}
/>
