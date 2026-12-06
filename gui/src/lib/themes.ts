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
  { id: "profiler-light", name: "Editor Light", scheme: "light", bg: "#d8dce4", sidebar: "#cdd2dc", panel: "#eceef2", panel2: "#e2e5eb", line: "#c3c9d4", text: "#14171b", mute: "#4a5362", brass: "#3a6cf4", teal: "#1b8a4b", blue: "#3a6cf4", red: "#cf3434", warn: "#d45f00", onAccent: "#ffffff" },
  { id: "profiler-dark", name: "Editor Dark", scheme: "dark", bg: "#0e1014", sidebar: "#0a0c10", panel: "#161a20", panel2: "#1b2028", line: "#272d37", text: "#e9ecf1", mute: "#a4adbb", brass: "#7da4ff", teal: "#62d68e", blue: "#7da4ff", red: "#ff8686", warn: "#f0b960", onAccent: "#0b1020" },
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
  { id: "everforest-dark", name: "Everforest Dark", scheme: "dark", bg: "#2d353b", sidebar: "#232a2e", panel: "#343f44", panel2: "#3d484d", line: "#475258", text: "#d3c6aa", mute: "#9da9a0", brass: "#a7c080", teal: "#a7c080", blue: "#7fbbb3", red: "#e67e80", warn: "#e69875", onAccent: "#2d353b" },
  { id: "everforest-light", name: "Everforest Light", scheme: "light", bg: "#fdf6e3", sidebar: "#efebd4", panel: "#fffbef", panel2: "#f4f0d9", line: "#e0dcc7", text: "#5c6a72", mute: "#6b7a73", brass: "#5f7a00", teal: "#5f7a00", blue: "#2f7fae", red: "#d9302d", warn: "#b85a10", onAccent: "#fdf6e3" },
  { id: "catppuccin-macchiato", name: "Catppuccin Macchiato", scheme: "dark", bg: "#24273a", sidebar: "#1e2030", panel: "#2a2d42", panel2: "#363a4f", line: "#494d64", text: "#cad3f5", mute: "#a5adcb", brass: "#c6a0f6", teal: "#8bd5ca", blue: "#8aadf4", red: "#ed8796", warn: "#f5a97f", onAccent: "#24273a" },
  { id: "gruvbox-dark", name: "Gruvbox Dark", scheme: "dark", bg: "#282828", sidebar: "#1d2021", panel: "#3c3836", panel2: "#504945", line: "#665c54", text: "#ebdbb2", mute: "#a89984", brass: "#fabd2f", teal: "#b8bb26", blue: "#83a598", red: "#fb4934", warn: "#fe8019", onAccent: "#282828" },
  { id: "gruvbox-light", name: "Gruvbox Light", scheme: "light", bg: "#fbf1c7", sidebar: "#ebdbb2", panel: "#f9f5d7", panel2: "#f2e5bc", line: "#d5c4a1", text: "#3c3836", mute: "#665c54", brass: "#af3a03", teal: "#79740e", blue: "#076678", red: "#9d0006", warn: "#af3a03", onAccent: "#fbf1c7" },
  { id: "solarized-dark", name: "Solarized Dark", scheme: "dark", bg: "#002b36", sidebar: "#00212b", panel: "#073642", panel2: "#0d4251", line: "#2a5560", text: "#93a1a1", mute: "#839496", brass: "#2aa198", teal: "#859900", blue: "#268bd2", red: "#dc322f", warn: "#cb4b16", onAccent: "#002b36" },
  { id: "solarized-light", name: "Solarized Light", scheme: "light", bg: "#fdf6e3", sidebar: "#eee8d5", panel: "#f7f0dc", panel2: "#eee8d5", line: "#d9d2bc", text: "#586e75", mute: "#657b83", brass: "#1f6f9e", teal: "#677800", blue: "#1f6f9e", red: "#dc322f", warn: "#b33e0f", onAccent: "#fdf6e3" },
  { id: "ayu-dark", name: "Ayu Dark", scheme: "dark", bg: "#0b0e14", sidebar: "#080a0f", panel: "#131721", panel2: "#1b1f29", line: "#242936", text: "#bfbdb6", mute: "#8a9199", brass: "#e6b450", teal: "#7fd962", blue: "#59c2ff", red: "#f07178", warn: "#ff8f40", onAccent: "#0b0e14" },
  { id: "ayu-mirage", name: "Ayu Mirage", scheme: "dark", bg: "#1f2430", sidebar: "#1a1f29", panel: "#242936", panel2: "#2d3340", line: "#363c4b", text: "#cccac2", mute: "#9a9fa9", brass: "#ffcc66", teal: "#87d96c", blue: "#73d0ff", red: "#f28779", warn: "#ffa759", onAccent: "#1f2430" },
  { id: "ayu-light", name: "Ayu Light", scheme: "light", bg: "#fcfcfc", sidebar: "#f0f0f0", panel: "#ffffff", panel2: "#f3f4f5", line: "#d9dbde", text: "#5c6166", mute: "#6c7076", brass: "#e07a00", teal: "#4c8f00", blue: "#2a7cc1", red: "#d94f4f", warn: "#b85d00", onAccent: "#1f2328" },
];
