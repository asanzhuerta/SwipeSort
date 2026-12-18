import { expect, it } from "vitest";
import { renamedTo, stemLength } from "./names";

it("starts a rename on the name, not on the extension", () => {
  expect(stemLength("factura luz.pdf", true)).toBe(11);
  expect(stemLength("copia.de.algo.tar", true)).toBe(13);
  expect(stemLength(".gitignore", true)).toBe(10);
  expect(stemLength("Fotos.2023", false)).toBe(10);
});

it("tells a new name from a move", () => {
  const folder = "C:\\Ejemplo\\Descargas";
  expect(renamedTo(folder, "C:\\Ejemplo\\descargas\\luz.pdf")).toBe("luz.pdf");
  expect(renamedTo(folder, "C:\\Ejemplo\\Facturas\\luz.pdf")).toBeNull();
  expect(renamedTo(folder, null)).toBeNull();
});
