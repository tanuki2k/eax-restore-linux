/** Whether the open editor page holds changes that haven't been written. The page sets it; the app asks before leaving.
 *  `sending` is set while the Submit page is sending: leaving then would lose the pull request links. */
export const guard = $state({ dirty: false, problems: 0, sending: false });
