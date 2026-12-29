import type { ExtractedLine } from "../tauri";
import type { ImageRect } from "./types";
import type { PointerPosition } from "./utils";

/** A word found in the capture, in image pixels. Words go in reading order. */
export interface PlacedWord extends ImageRect {
  text: string;
  line: number;
  /** What goes before it when the word before is copied too. */
  before: " " | "\n" | "\n\n";
}

/** Words from one to another, both included. */
export interface WordRange {
  start: number;
  end: number;
}

export function placeWords(
  lines: ExtractedLine[],
  imageWidth: number,
  imageHeight: number,
): PlacedWord[] {
  return lines.flatMap((line, index) =>
    line.words.map((word, position) => ({
      text: word.text,
      line: index,
      before: position > 0 ? " " : line.paragraph_start ? "\n\n" : "\n",
      x: word.x * imageWidth,
      y: word.y * imageHeight,
      width: word.width * imageWidth,
      height: word.height * imageHeight,
    })),
  );
}

/** Counts more than the distance to the side, so a drag past a line stays on it. */
const VERTICAL_WEIGHT = 4;

/** The word closest to a point, or -1 when there are none. */
export function nearestWord(words: PlacedWord[], at: PointerPosition): number {
  let nearest = -1;
  let best = Infinity;
  words.forEach((word, index) => {
    const dx = Math.max(word.x - at.x, at.x - word.x - word.width, 0);
    const dy = Math.max(word.y - at.y, at.y - word.y - word.height, 0);
    const distance = dx + dy * VERTICAL_WEIGHT;
    if (distance < best) {
      best = distance;
      nearest = index;
    }
  });
  return nearest;
}

/** The word under a point, or -1. */
export function wordAt(words: PlacedWord[], at: PointerPosition): number {
  return words.findIndex(
    (word) =>
      at.x >= word.x &&
      at.x <= word.x + word.width &&
      at.y >= word.y &&
      at.y <= word.y + word.height,
  );
}

export function rangeBetween(a: number, b: number): WordRange {
  return { start: Math.min(a, b), end: Math.max(a, b) };
}

export function lineRange(words: PlacedWord[], index: number): WordRange {
  const { line } = words[index];
  let start = index;
  let end = index;
  while (words[start - 1]?.line === line) start -= 1;
  while (words[end + 1]?.line === line) end += 1;
  return { start, end };
}

/** In reading order, with those that share or touch words joined. */
export function mergeRanges(ranges: WordRange[]): WordRange[] {
  const merged: WordRange[] = [];
  for (const range of [...ranges].sort((a, b) => a.start - b.start)) {
    const last = merged[merged.length - 1];
    if (last && range.start <= last.end + 1) last.end = Math.max(last.end, range.end);
    else merged.push({ ...range });
  }
  return merged;
}

/** Text of the ranges as it reads in the capture. Separate pieces go on their own lines. */
export function selectedText(words: PlacedWord[], ranges: WordRange[]): string {
  return mergeRanges(ranges)
    .map(({ start, end }) =>
      words
        .slice(start, end + 1)
        .map((word, index) => (index > 0 ? word.before + word.text : word.text))
        .join(""),
    )
    .join("\n");
}

/** One box for each run of words next to each other on a line, to mark them. */
export function wordStrips(words: PlacedWord[]): ImageRect[] {
  const strips: ImageRect[] = [];
  words.forEach((word, index) => {
    const last = strips[strips.length - 1];
    const previous = words[index - 1];
    const gap = last ? word.x - (last.x + last.width) : 0;
    if (last && previous.line === word.line && gap <= Math.max(last.height, word.height)) {
      const right = Math.max(last.x + last.width, word.x + word.width);
      const bottom = Math.max(last.y + last.height, word.y + word.height);
      last.y = Math.min(last.y, word.y);
      last.width = right - last.x;
      last.height = bottom - last.y;
    } else {
      strips.push({ x: word.x, y: word.y, width: word.width, height: word.height });
    }
  });
  return strips;
}
