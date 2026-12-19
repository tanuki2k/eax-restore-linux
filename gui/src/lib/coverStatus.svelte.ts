/** Where each screen's artwork lookup stands, so a card with no art can say why. */
export const coverStatus = $state<{ library: "idle" | "loading" | "done"; editor: "idle" | "loading" | "done" }>({
  library: "idle",
  editor: "idle",
});
