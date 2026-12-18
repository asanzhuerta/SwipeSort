import { expect, it } from "vitest";
import { parseProblem } from "./problems";

it("reads every form the engine writes", () => {
  expect(parseProblem("in_use")).toEqual({ kind: "plain", name: "in_use" });
  expect(parseProblem("protected:cloud")).toEqual({
    kind: "protected",
    zone: "cloud",
  });
  expect(parseProblem("contains_protected:user_choice")).toEqual({
    kind: "containsProtected",
    zone: "userChoice",
  });
  expect(parseProblem("system:5")).toEqual({ kind: "system", code: 5 });
});

it("keeps what it does not know, to show it as it came", () => {
  expect(parseProblem("protected:moon")).toEqual({
    kind: "unknown",
    text: "protected:moon",
  });
  expect(parseProblem("something_new")).toEqual({
    kind: "unknown",
    text: "something_new",
  });
});
