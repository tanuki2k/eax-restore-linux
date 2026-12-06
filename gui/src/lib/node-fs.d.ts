// The one Node call the theme test makes, typed here so the project doesn't need all of @types/node.
declare module "node:fs" {
  export function readFileSync(path: URL, encoding: "utf8"): string;
}
