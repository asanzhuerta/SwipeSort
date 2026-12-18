import { expect, it } from "vitest";
import type { CardView } from "./bindings/CardView";
import { kindOf, metaOf, proposalOf, titleOf } from "./cardText";
import { en } from "./i18n/en";
import { es } from "./i18n/es";

const photo: CardView = {
  id: 1,
  kind: "file",
  project: null,
  group: null,
  name: "IMG_20230812_2041.jpg",
  extension: "jpg",
  category: "image",
  location: "Fotos",
  folder: "D:\\Ejemplo\\Fotos",
  bytes: 4.1 * 1024 * 1024 + 1,
  files: 1,
  folders: 0,
  modified: 0,
  created: 0,
  changed: new Date(2023, 7, 12, 20, 41).getTime(),
  preview: "image",
  hints: [],
  cautions: [],
  suggestion: null,
  moveLock: null,
  outLock: null,
  confirmOut: false,
  canEnter: false,
  canOpen: true,
};

it("tells what a file is, its size, when it changed and where it is", () => {
  expect(kindOf(photo, es)).toBe("Imagen");
  expect(metaOf(photo, es, "Descargas")).toBe(
    "4,10 MB · modificado el 12 de agosto de 2023 · en Descargas\\Fotos",
  );
  expect(metaOf({ ...photo, location: "" }, en, "Downloads")).toBe(
    "4.10 MB · modified on 12 August 2023 · in Downloads",
  );
  expect(metaOf({ ...photo, location: "" }, en)).toBe(
    "4.10 MB · modified on 12 August 2023 · at the top of the folder",
  );
});

it("says why a folder is proposed and how sure it is", () => {
  expect(proposalOf(photo, es)).toBeNull();
  const proposed: CardView = {
    ...photo,
    suggestion: {
      folder: "Personal\\Documentos",
      full: "C:\\Ejemplo\\Personal\\Documentos",
      reason: { kind: "document" },
      confidence: "low",
      rename: null,
    },
  };
  expect(proposalOf(proposed, es)).toBe("Es un documento · una idea");
});

it("names a group by what it gathers", () => {
  const group = {
    ...photo,
    kind: "group" as const,
    group: { reason: "screenshots" as const, count: 37, year: 2023, month: 3 },
  };
  expect(kindOf(group, es)).toBe("Grupo");
  expect(titleOf(group, es)).toBe("37 capturas de marzo de 2023");
});

it("names a project by its kind, and counts what a folder holds", () => {
  const project = {
    ...photo,
    kind: "project" as const,
    project: "reaper",
    files: 214,
    changed: 0,
  };
  expect(kindOf(project, en)).toBe("REAPER project");
  expect(metaOf(project, en)).toBe("4.10 MB · 214 files · in Fotos");
});
