// JSON split into coloured pieces. Works on half-typed text too: whatever isn't recognised stays plain,
// and the pieces always join back into exactly what went in.

export type Token = { kind: "key" | "string" | "number" | "word" | "plain"; text: string };

const PATTERN = /("(?:\\.|[^"\\\n])*")(?=(\s*:)?)|\b(?:true|false|null)\b|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g;

export function tokens(text: string): Token[] {
  const out: Token[] = [];
  let at = 0;
  for (const m of text.matchAll(PATTERN)) {
    if (m.index > at) out.push({ kind: "plain", text: text.slice(at, m.index) });
    const kind = m[1] ? (m[2] !== undefined ? "key" : "string") : /^[tfn]/.test(m[0]) ? "word" : "number";
    out.push({ kind, text: m[0] });
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push({ kind: "plain", text: text.slice(at) });
  return out;
}
