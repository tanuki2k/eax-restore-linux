import { editorGames, editorStale, fetchEditorCovers, getEditor, prepareEditor, rebuildDatabase } from "./api";
import { checkCovers, forgetCoverCheck } from "./coverCheck";
import { problemsOf, type EditorGroup, type EditorProblem, type EditorRow, type EditorSort } from "./editor";
import { editorText } from "./strings";

/** What the Editor's front page and its profile pages share: the profiles and the state of the files behind them. */
export const ed = $state({
  rows: [] as EditorRow[],
  phase: "preparing" as "preparing" | "failed" | "ready",
  error: null as string | null,
  /** An error about the whole page or something just pressed, shown as a pop-up. */
  alert: null as { title: string; intro?: string; problems: EditorProblem[] } | null,
  tools: false,
  stale: [] as string[],
  branch: null as string | null,
  rebuilding: false,
  refreshing: false,
  rebuilt: false,
  adding: false,
  // Kept here so the search is still there after a trip to the Library.
  query: "",
  // The front page's filters and layout, kept for the same reason.
  group: "all" as EditorGroup,
  store: "",
  sort: "name" as EditorSort,
  descending: false,
  layout: "grid" as "grid" | "list",
});

export async function loadEditorList() {
  ed.phase = "preparing";
  ed.error = null;
  try {
    await prepareEditor();
    ed.rows = await editorGames();
    const info = await getEditor();
    ed.tools = info.tools;
    ed.branch = info.branch;
    ed.stale = ed.tools ? await editorStale() : [];
    ed.phase = "ready";
  } catch (e) {
    ed.error = String(e);
    ed.phase = "failed";
  }
}

/** After a save or a new file: the list's counts and ratings may have changed. */
export async function refreshRows() {
  try {
    ed.rows = await editorGames();
  } catch (e) {
    ed.alert = { title: editorText.alert.refreshTitle, problems: problemsOf(e) };
  }
}

/** The refresh button: re-read the profile files, so new ones show without reopening the app. An open profile isn't touched. */
export async function rescanList() {
  ed.refreshing = true;
  try {
    ed.rows = await editorGames();
    ed.stale = ed.tools ? await editorStale() : [];
    ed.alert = null;
    // A new or renamed profile has no cover yet, so look again rather than wait for the app to reopen.
    forgetCoverCheck("editor");
    void checkCovers("editor", fetchEditorCovers, refreshRows);
  } catch (e) {
    ed.alert = { title: editorText.alert.refreshTitle, problems: problemsOf(e) };
  } finally {
    ed.refreshing = false;
  }
}

export async function rebuild() {
  ed.rebuilding = true;
  ed.rebuilt = false;
  try {
    await rebuildDatabase();
    ed.rows = await editorGames();
    ed.stale = await editorStale();
    ed.rebuilt = true;
    ed.alert = null;
  } catch (e) {
    const problems = problemsOf(e);
    const files = problems.filter((x) => x.id).length;
    ed.alert = { title: editorText.alert.rebuildTitle, intro: files ? editorText.alert.rebuildIntro(files) : undefined, problems };
  } finally {
    ed.rebuilding = false;
  }
}
