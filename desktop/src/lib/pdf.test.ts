import { expect, it } from "vitest";
import { fitting } from "./pdf";

it("fits a whole page in the card", () => {
  const a4 = { width: 595, height: 842 };
  expect(fitting(a4, { width: 560, height: 280 })).toBeCloseTo(280 / 842);
  expect(fitting(a4, { width: 300, height: 2000 })).toBeCloseTo(300 / 595);
});
