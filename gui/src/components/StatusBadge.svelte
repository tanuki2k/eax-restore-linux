<script lang="ts">
  import { statusLabel, type StatusKind } from "../lib/api";

  let { status }: { status: StatusKind } = $props();
</script>

<span class="badge {status}"><i></i>{statusLabel(status)}</span>

<style>
  .badge {
    display: inline-flex;
    gap: 7px;
    align-items: center;
    width: max-content;
    padding: 2px 10px 2px 8px;
    border: 1px solid var(--line);
    border-radius: 99px;
    color: var(--mute);
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
  }
  i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #55626d;
  }
  .enabled { color: var(--teal); border-color: #245a52; background: #12241f; }
  .enabled i { background: var(--teal); }
  .ready { color: var(--brass); border-color: #5a4a22; background: #231d0e; }
  .ready i { background: var(--brass); }
  .cant_install { color: var(--red); border-color: #5a2e26; background: #24130f; }
  .cant_install i { background: var(--red); }
</style>
