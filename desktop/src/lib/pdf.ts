// The first page of a PDF, drawn with pdf.js. Nothing in the file runs (RF-34).

/** The room the page has, in CSS pixels. */
export interface Room {
  width: number;
  height: number;
}

/** The scale that fits a page in the room, whole. */
export function fitting(page: Room, room: Room): number {
  return Math.min(room.width / page.width, room.height / page.height);
}

export async function drawFirstPage(
  data: ArrayBuffer,
  canvas: HTMLCanvasElement,
  room: Room,
): Promise<void> {
  const pdfjs = await import("pdfjs-dist");
  const worker = await import("pdfjs-dist/build/pdf.worker.min.mjs?url");
  pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
  // pdf.js 6 never builds code from a file; forms (XFA) stay off.
  const loading = pdfjs.getDocument({ data, enableXfa: false });
  try {
    const document = await loading.promise;
    const page = await document.getPage(1);
    const shown = page.getViewport({
      scale: fitting(page.getViewport({ scale: 1 }), room),
    });
    // Drawn with the pixels of the screen, shown at the size that fits.
    const viewport = page.getViewport({
      scale: shown.scale * window.devicePixelRatio,
    });
    canvas.width = Math.floor(viewport.width);
    canvas.height = Math.floor(viewport.height);
    canvas.style.width = `${Math.floor(shown.width)}px`;
    canvas.style.height = `${Math.floor(shown.height)}px`;
    await page.render({ canvas, viewport }).promise;
  } finally {
    await loading.destroy();
  }
}
