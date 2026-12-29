import { describe, expect, it } from "vitest";
import {
  lineRange,
  mergeRanges,
  nearestWord,
  placeWords,
  selectedText,
  wordAt,
  wordStrips,
} from "./text-selection";

const box = (text: string, x: number, y: number) => ({ text, x, y, width: 0.1, height: 0.1 });
const lines = [
  { paragraph_start: true, words: [box("one", 0, 0), box("two", 0.12, 0), box("far", 0.8, 0)] },
  { paragraph_start: false, words: [box("three", 0, 0.2)] },
  { paragraph_start: true, words: [box("four", 0, 0.6), box("five", 0.12, 0.6)] },
];
const words = placeWords(lines, 1000, 500);

describe("text selection", () => {
  it("places the words in image pixels", () => {
    expect(words[1]).toMatchObject({ x: 120, y: 0, width: 100, height: 50, line: 0 });
  });

  it("copies with the spaces and line breaks of the capture", () => {
    expect(selectedText(words, [{ start: 1, end: 4 }])).toBe("two far\nthree\n\nfour");
  });

  it("puts separate pieces on their own lines, in reading order", () => {
    const ranges = [
      { start: 5, end: 5 },
      { start: 0, end: 0 },
    ];
    expect(selectedText(words, ranges)).toBe("one\nfive");
    expect(selectedText(words, [])).toBe("");
  });

  it("joins ranges that overlap or touch", () => {
    const ranges = [
      { start: 3, end: 4 },
      { start: 0, end: 1 },
      { start: 2, end: 3 },
    ];
    expect(mergeRanges(ranges)).toEqual([{ start: 0, end: 4 }]);
  });

  it("finds the word under a point, or the closest one of that line", () => {
    expect(wordAt(words, { x: 130, y: 20 })).toBe(1);
    expect(wordAt(words, { x: 500, y: 20 })).toBe(-1);
    // Past the end of a line: closer to another line than to its last word.
    expect(nearestWord(words, { x: 400, y: 325 })).toBe(5);
    expect(nearestWord([], { x: 0, y: 0 })).toBe(-1);
  });

  it("finds the whole line of a word", () => {
    expect(lineRange(words, 1)).toEqual({ start: 0, end: 2 });
    expect(lineRange(words, 5)).toEqual({ start: 4, end: 5 });
  });

  it("marks words next to each other as one", () => {
    expect(wordStrips(words).map(({ x, width }) => [x, width])).toEqual([
      [0, 220],
      [800, 100],
      [0, 100],
      [0, 220],
    ]);
  });
});
