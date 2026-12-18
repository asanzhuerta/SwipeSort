// Why the engine refused something, read from its stable text: `in_use`,
// `protected:cloud`, `contains_protected:user_choice` or `system:5`.
import type { Problem } from "./bindings/Problem";
import type { ZoneName } from "./bindings/ZoneName";

export const PLAIN = [
  "missing",
  "changed",
  "in_use",
  "access_denied",
  "unreadable",
  "name_taken",
  "already_there",
  "into_itself",
  "destination_leaving",
  "contains_kept",
  "contains_blocked",
  "disk_missing",
  "through_link",
  "risk_not_checked",
  "origin_moved",
  "unclear",
  "disk_full",
] as const;

export type PlainProblem = (typeof PLAIN)[number];

export type ParsedProblem =
  | { kind: "plain"; name: PlainProblem }
  | { kind: "protected"; zone: ZoneName }
  | { kind: "containsProtected"; zone: ZoneName }
  | { kind: "system"; code: number }
  | { kind: "unknown"; text: string };

const ZONES: readonly ZoneName[] = [
  "windows",
  "programs",
  "programData",
  "programDocuments",
  "cloud",
  "userFolder",
  "diskSystem",
  "review",
  "userChoice",
];

function zoneOf(text: string): ZoneName | undefined {
  const camel = text.replace(/_([a-z])/g, (_, letter: string) =>
    letter.toUpperCase(),
  );
  return ZONES.find((zone) => zone === camel);
}

export function parseProblem(problem: Problem): ParsedProblem {
  const plain = PLAIN.find((name) => name === problem);
  if (plain) return { kind: "plain", name: plain };
  const [head, tail = ""] = problem.split(":", 2);
  const zone = zoneOf(tail);
  if (head === "protected" && zone) return { kind: "protected", zone };
  if (head === "contains_protected" && zone)
    return { kind: "containsProtected", zone };
  const code = Number(tail);
  if (head === "system" && Number.isInteger(code))
    return { kind: "system", code };
  return { kind: "unknown", text: problem };
}
