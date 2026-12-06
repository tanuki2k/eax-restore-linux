/** Whether the open editor page holds changes that haven't been written. The page sets it; the app asks before leaving. */
export const guard = $state({ dirty: false, problems: 0 });
