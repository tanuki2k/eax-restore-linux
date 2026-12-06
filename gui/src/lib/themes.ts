/** The look of each theme: a value for every colour the app draws with (see tokens.css). */
export interface Theme {
  id: string;
  name: string;
  scheme: "dark" | "light";
  bg: string;
  sidebar: string;
  panel: string;
  panel2: string;
  line: string;
  text: string;
  mute: string;
  /** The accent: buttons, the active step, focus rings. */
  brass: string;
  teal: string;
  blue: string;
  red: string;
  warn: string;
  /** Text on the accent colour. */
  onAccent: string;
}

/** The look the app has always had. It needs no `data-theme`, since tokens.css sets it. */
export const DEFAULT_THEME: Theme = {
  id: "brass",
  name: "Brass",
  scheme: "dark",
  bg: "#0f1317",
  sidebar: "#0b0f12",
  panel: "#161c22",
  panel2: "#1b232b",
  line: "#25303a",
  text: "#e4e9ed",
  mute: "#8b98a5",
  brass: "#c8a24a",
  teal: "#3fb8a6",
  blue: "#6fa8ff",
  red: "#e0705a",
  warn: "#d9825b",
  onAccent: "#1a1405",
};

export const THEMES: Theme[] = [
  DEFAULT_THEME,
  { id: "profiler-light", name: "Profiler Light", scheme: "light", bg: "#d8dce4", sidebar: "#cdd2dc", panel: "#eceef2", panel2: "#e2e5eb", line: "#c3c9d4", text: "#14171b", mute: "#4a5362", brass: "#3a6cf4", teal: "#1b8a4b", blue: "#3a6cf4", red: "#cf3434", warn: "#d45f00", onAccent: "#ffffff" },
  { id: "profiler-dark", name: "Profiler Dark", scheme: "dark", bg: "#0e1014", sidebar: "#0a0c10", panel: "#161a20", panel2: "#1b2028", line: "#272d37", text: "#e9ecf1", mute: "#a4adbb", brass: "#7da4ff", teal: "#62d68e", blue: "#7da4ff", red: "#ff8686", warn: "#f0b960", onAccent: "#0b1020" },
  { id: "nord", name: "Nord", scheme: "dark", bg: "#2e3440", sidebar: "#272c36", panel: "#3b4252", panel2: "#434c5e", line: "#4c566a", text: "#eceff4", mute: "#a5b1c8", brass: "#88c0d0", teal: "#a3be8c", blue: "#81a1c1", red: "#bf616a", warn: "#d08770", onAccent: "#2e3440" },
  { id: "dracula", name: "Dracula", scheme: "dark", bg: "#282a36", sidebar: "#21222c", panel: "#343746", panel2: "#3d4054", line: "#4b4f66", text: "#f8f8f2", mute: "#9aa0c0", brass: "#bd93f9", teal: "#50fa7b", blue: "#8be9fd", red: "#ff5555", warn: "#ffb86c", onAccent: "#282a36" },
  { id: "catppuccin-mocha", name: "Catppuccin Mocha", scheme: "dark", bg: "#1e1e2e", sidebar: "#181825", panel: "#262637", panel2: "#313244", line: "#45475a", text: "#cdd6f4", mute: "#a6adc8", brass: "#cba6f7", teal: "#94e2d5", blue: "#89b4fa", red: "#f38ba8", warn: "#fab387", onAccent: "#1e1e2e" },
  { id: "catppuccin-latte", name: "Catppuccin Latte", scheme: "light", bg: "#eff1f5", sidebar: "#e6e9ef", panel: "#fafbfd", panel2: "#dce0e8", line: "#bcc0cc", text: "#4c4f69", mute: "#5c5f77", brass: "#8839ef", teal: "#179299", blue: "#1e66f5", red: "#d20f39", warn: "#d9560a", onAccent: "#eff1f5" },
  { id: "tokyo-night", name: "Tokyo Night", scheme: "dark", bg: "#1a1b26", sidebar: "#16161e", panel: "#1f2335", panel2: "#292e42", line: "#3b4261", text: "#c0caf5", mute: "#9aa5ce", brass: "#7aa2f7", teal: "#73daca", blue: "#7dcfff", red: "#f7768e", warn: "#ff9e64", onAccent: "#1a1b26" },
  { id: "adwaita-dark", name: "Adwaita Dark", scheme: "dark", bg: "#242424", sidebar: "#1e1e1e", panel: "#303030", panel2: "#3a3a3a", line: "#454545", text: "#f2f2f2", mute: "#aaa9a6", brass: "#78aeed", teal: "#57e389", blue: "#78aeed", red: "#ff7b63", warn: "#ffa348", onAccent: "#1d1d1d" },
  { id: "adwaita-light", name: "Adwaita Light", scheme: "light", bg: "#fafafa", sidebar: "#ebebeb", panel: "#ffffff", panel2: "#f0f0f0", line: "#d5d5d5", text: "#2e3436", mute: "#5e5c64", brass: "#1c71d8", teal: "#26a269", blue: "#1c71d8", red: "#c01c28", warn: "#c64600", onAccent: "#ffffff" },
  { id: "breeze-dark", name: "Breeze Dark", scheme: "dark", bg: "#31363b", sidebar: "#232629", panel: "#3b4045", panel2: "#4d5257", line: "#54595e", text: "#eff0f1", mute: "#a1a9b1", brass: "#3daee9", teal: "#27ae60", blue: "#3daee9", red: "#da4453", warn: "#f67400", onAccent: "#232629" },
  { id: "breeze-light", name: "Breeze Light", scheme: "light", bg: "#eff0f1", sidebar: "#e3e5e7", panel: "#fcfcfc", panel2: "#e0e2e4", line: "#bdc3c7", text: "#232627", mute: "#5f656b", brass: "#3daee9", teal: "#27ae60", blue: "#2980b9", red: "#da4453", warn: "#d35400", onAccent: "#232627" },
  { id: "doomed-dark", name: "Doomed Dark", scheme: "dark", bg: "#1c1e1e", sidebar: "#161818", panel: "#282c34", panel2: "#2d3139", line: "#3f444a", text: "#fffcf8", mute: "#bbc2cf", brass: "#51afef", teal: "#98be65", blue: "#46d9ff", red: "#ff6b5a", warn: "#f2c481", onAccent: "#1c1e1e" },
  { id: "doomed-light", name: "Doomed Light", scheme: "light", bg: "#f0f0f0", sidebar: "#e4e4e4", panel: "#fafafa", panel2: "#e6e6e6", line: "#c6c7c7", text: "#383a42", mute: "#5a5c63", brass: "#3468d8", teal: "#50a14f", blue: "#0184bc", red: "#e45649", warn: "#986801", onAccent: "#fafafa" },
];
