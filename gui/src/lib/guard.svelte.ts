/** Whether the open editor page holds changes that haven't been written. The page sets it; the app asks before leaving.
 *  `sending` is set while the Submit page is sending or the DirectMusic tool is installing: leaving then
 *  would lose the pull request links, or stop before the last game. */
export const guard = $state({ dirty: false, problems: 0, sending: false });
