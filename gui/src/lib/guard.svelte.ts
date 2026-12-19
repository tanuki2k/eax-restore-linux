/** Whether the open editor page holds changes that haven't been written. The page sets it; the app asks before leaving.
 *  `sending` is set while the Submit page is sending or a Tools table is running its jobs: leaving then
 *  would lose the pull request links, or stop before the last game. */
export const guard = $state({
  dirty: false,
  problems: 0,
  sending: false,
  /** Writes the open profile; resolves to whether it was saved. The page sets it so the leave prompt can offer "Save and leave". */
  save: null as (() => Promise<boolean>) | null,
});
