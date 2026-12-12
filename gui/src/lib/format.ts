import { detail } from "./strings";

const MONTHS = [
  "January", "February", "March", "April", "May", "June",
  "July", "August", "September", "October", "November", "December",
];

/** "2000-06-23" as "23 June 2000"; anything else comes back as it was. */
export function formatReleased(released: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(released);
  if (!m) return released;
  const month = MONTHS[Number(m[2]) - 1];
  return month ? `${Number(m[3])} ${month} ${m[1]}` : released;
}

export const storeLabel = (store: string): string => detail.store[store] ?? store;

/** The grid badge: the store, then the launcher that runs this copy ("GOG · Lutris"). */
export const badgeLabel = (store: string | null, via: string | null): string =>
  [store ? storeLabel(store) : null, via].filter(Boolean).join(" · ");

const APIS: Record<string, string> = { directsound3d: "DirectSound3D", openal: "OpenAL" };
export const apiLabel = (api: string): string => APIS[api] ?? api;

/** A file's date for a list column: "7 Nov 2026" from seconds since 1970. */
export function formatDay(seconds: number): string {
  const d = new Date(seconds * 1000);
  return `${d.getDate()} ${MONTHS[d.getMonth()].slice(0, 3)} ${d.getFullYear()}`;
}

/** A folder's size as a person would say it. */
export function formatSize(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  return `${Math.max(1, Math.round(bytes / 1e6))} MB`;
}

/** A cache's size: "0 bytes", "12 KB", "3.4 MB". */
export function formatBytes(bytes: number): string {
  if (bytes < 1000) return bytes === 1 ? "1 byte" : `${bytes} bytes`;
  if (bytes < 1e6) return `${Math.round(bytes / 1e3)} KB`;
  if (bytes < 1e9) return `${(bytes / 1e6).toFixed(bytes < 1e7 ? 1 : 0)} MB`;
  return `${(bytes / 1e9).toFixed(1)} GB`;
}
