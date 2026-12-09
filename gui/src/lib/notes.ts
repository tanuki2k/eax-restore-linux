/** Release notes are Markdown, but only paragraphs, bullets, **bold** and GitHub links are drawn; everything else stays literal text. */
export type Inline = { kind: "text" | "bold"; text: string } | { kind: "link"; text: string; href: string };
export type Block = { kind: "p"; inlines: Inline[] } | { kind: "ul"; items: Inline[][] };

const GITHUB = "https://github.com/";

function inlines(line: string): Inline[] {
  const out: Inline[] = [];
  const push = (text: string) => {
    if (!text) return;
    const last = out[out.length - 1];
    if (last?.kind === "text") last.text += text;
    else out.push({ kind: "text", text });
  };
  const token = /\*\*([^*]+)\*\*|\[([^\]]+)\]\(([^)\s]+)\)/g;
  let at = 0;
  for (let m = token.exec(line); m; m = token.exec(line)) {
    push(line.slice(at, m.index));
    if (m[1] !== undefined) out.push({ kind: "bold", text: m[1] });
    else if (m[3].startsWith(GITHUB)) out.push({ kind: "link", text: m[2], href: m[3] });
    else push(m[2]);
    at = m.index + m[0].length;
  }
  push(line.slice(at));
  return out;
}

export function parseNotes(markdown: string): Block[] {
  const blocks: Block[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) blocks.push({ kind: "p", inlines: inlines(para.join(" ")) });
    para = [];
  };
  for (const raw of markdown.split(/\r?\n/)) {
    const line = raw.trim();
    const bullet = /^[-*]\s+(.*)$/.exec(line);
    if (!line) {
      flush();
    } else if (bullet) {
      flush();
      const last = blocks[blocks.length - 1];
      if (last?.kind === "ul") last.items.push(inlines(bullet[1]));
      else blocks.push({ kind: "ul", items: [inlines(bullet[1])] });
    } else {
      para.push(line);
    }
  }
  flush();
  return blocks;
}

/** The notes bundled for this version, or null when there are none to show. */
export function pickNotes(files: Record<string, string>, version: string | null): string | null {
  if (!version) return null;
  const name = `/gui-v${version}.md`;
  const path = Object.keys(files).find((p) => p.endsWith(name));
  const text = path ? files[path] : "";
  return text.trim() ? text : null;
}
