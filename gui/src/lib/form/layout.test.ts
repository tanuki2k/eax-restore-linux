import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { hasStoreId, PLACED, ratingOf, setSpeakers, speakersOf, storeFields, tabCount, usesDirectSound } from "./layout";

const schema = JSON.parse(readFileSync(new URL("../../../../data/schema.json", import.meta.url), "utf8"));

function schemaFields(): string[] {
  const p = schema.properties;
  const keys = (o: { properties: object }) => Object.keys(o.properties);
  const alsoft = p.install.properties.alsoft_ini.properties as Record<string, { properties: object }>;
  return [
    ...Object.keys(p).filter((k) => !["$schema", "stores", "eax", "install", "game_config"].includes(k)),
    ...keys(p.eax).map((k) => `eax.${k}`),
    ...new Set([...keys(schema.$defs.store), ...keys(schema.$defs.non_store)].map((k) => `stores.${k}`)),
    ...keys(p.install).filter((k) => k !== "alsoft_ini").map((k) => `install.${k}`),
    ...Object.entries(alsoft).flatMap(([g, v]) => keys(v).map((k) => `install.alsoft_ini.${g}.${k}`)),
    ...keys(schema.$defs.config_file).map((k) => `files.${k}`),
    ...keys(schema.$defs.setting).filter((k) => k !== "only_if").map((k) => `setting.${k}`),
    ...keys(schema.$defs.setting.properties.only_if).map((k) => `setting.only_if.${k}`),
  ];
}

describe("placement", () => {
  it("puts every schema field on exactly one tab", () => {
    expect(Object.values(PLACED).flat().sort()).toEqual(schemaFields().sort());
  });

  it("offers each store only its own fields", () => {
    expect(storeFields("steam")).not.toContain("rollback_builds");
    expect(storeFields("steam")).toContain("beta_branch");
    expect(storeFields("gog")).toContain("rollback_builds");
    expect(storeFields("gog")).toContain("rollback_version");
    expect(storeFields("gog")).toContain("rollback_steps_by_launcher");
    expect(storeFields("steam")).not.toContain("rollback_version");
    expect(storeFields("gog")).not.toContain("beta_branch");
    expect(storeFields("gog")).not.toContain("companion_apps");
    expect(storeFields("gog")).not.toContain("official_patches");
  });

  it("offers a non-store copy no ID and no rollback, but its official patches", () => {
    const f = storeFields("non_store");
    for (const k of ["id", "delisted", "id_source", "rollback_steps", "rollback_steps_by_launcher", "rollback_version", "beta_branch", "rollback_builds", "companion_apps"]) expect(f).not.toContain(k);
    for (const k of ["official_patches", "patches", "compatibility", "api", "problem", "store_details", "extra_exe_folders"].filter((k) => k !== "patches")) expect(f).toContain(k);
  });
});

describe("rules", () => {
  it("counts a store's DirectSound3D override", () => {
    expect(usesDirectSound({ eax: { api: "openal" }, stores: { gog: {} } })).toBe(false);
    expect(usesDirectSound({ eax: { api: "openal" }, stores: { gog: { api: "directsound3d" } } })).toBe(true);
    expect(usesDirectSound({ eax: {}, stores: {} })).toBe(true);
  });

  it("takes a store's own rating first", () => {
    const game = { compatibility: "verified", stores: { gog: { compatibility: "playable" }, steam: {} } };
    expect(ratingOf(game, "gog")).toBe("playable");
    expect(ratingOf(game, "steam")).toBe("verified");
  });

  it("finds a game by a store ID only once one is filled in", () => {
    expect(hasStoreId({})).toBe(false);
    expect(hasStoreId({ stores: { steam: {} } })).toBe(false);
    expect(hasStoreId({ stores: { steam: {}, gog: { id: 1 } } })).toBe(true);
  });

  it("counts what each tab holds", () => {
    const game = {
      stores: { steam: {}, gog: {} },
      install: { tweaks: ["eax_unified", "expand_audio_limits"], alsoft_ini: { reverb: { boost: "6" } } },
      game_config: { audio_settings: [{}], optional_settings: [{}, {}] },
    };
    expect(tabCount(game, "stores")).toBe(2);
    expect(tabCount(game, "compat")).toBe(1);
    expect(tabCount(game, "openal")).toBe(2);
    expect(tabCount(game, "game")).toBe(3);
    expect(tabCount(game, "general")).toBe(0);
    expect(tabCount({ patches: [{}, {}], stores: { steam: { patches: [{}] }, gog: {} } }, "patches")).toBe(3);
  });

  it("writes one speaker as text and several as a list, in the schema's order", () => {
    const s: { only_if?: { speakers?: string | string[]; stores?: string[] } } = {};
    setSpeakers(s, ["matrix"]);
    expect(s.only_if?.speakers).toBe("matrix");
    setSpeakers(s, ["surround61", "surround51"]);
    expect(s.only_if?.speakers).toEqual(["surround51", "surround61"]);
    expect(speakersOf(s.only_if)).toEqual(["surround51", "surround61"]);
    setSpeakers(s, []);
    expect(s.only_if).toBeUndefined();
    const keeps = { only_if: { stores: ["gog"], speakers: "quad" as string | string[] } };
    setSpeakers(keeps, []);
    expect(keeps.only_if).toEqual({ stores: ["gog"] });
  });
});
