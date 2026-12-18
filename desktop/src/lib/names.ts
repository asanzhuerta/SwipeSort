// Names of files: the part a rename starts on, and a rename told apart from a
// move in the lists of decisions.

/** How much of a name is its own, without the extension of a file. */
export function stemLength(name: string, file: boolean): number {
  const dot = name.lastIndexOf(".");
  return file && dot > 0 ? dot : name.length;
}

/** The new name, when a decision only renames: it stays in `folder`. */
export function renamedTo(
  folder: string,
  destination: string | null,
): string | null {
  if (!destination) return null;
  const cut = destination.lastIndexOf("\\");
  if (cut < 0) return null;
  const sameFolder =
    destination.slice(0, cut).toLowerCase() === folder.toLowerCase();
  return sameFolder ? destination.slice(cut + 1) : null;
}
