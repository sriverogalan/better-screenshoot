import { describe, expect, it } from "vitest";
import type { AppLocale } from "@better-screenshoot/shared-types";
import { version as currentVersion } from "../../package.json";
import { newSince, parseChanges, releaseNotes } from "./changelog";

const LANGUAGES: AppLocale[] = ["en", "es", "fr", "de", "pt", "it"];
const versions = (list: { version: string }[]) => list.map((release) => release.version);

describe("changelog", () => {
  it("has this version in every language", () => {
    for (const locale of LANGUAGES) {
      expect(versions(releaseNotes(locale)), locale).toContain(currentVersion);
    }
  });

  it("tells the same changes in every language", () => {
    for (const release of releaseNotes("en")) {
      for (const locale of LANGUAGES) {
        const translated = releaseNotes(locale).find(({ version }) => version === release.version);
        expect(translated?.changes, `${release.version} ${locale}`).toHaveLength(
          release.changes.length,
        );
      }
    }
  });

  it("puts the newest version first", () => {
    const list = versions(releaseNotes("es"));
    expect(list.indexOf("0.13.0")).toBeLessThan(list.indexOf("0.12.0"));
  });

  it("leaves out the comment for whoever writes the notes", () => {
    expect(parseChanges("<!--\n- not this\n-->\n- One\n- Two `code`\n")).toEqual([
      "One",
      "Two `code`",
    ]);
  });

  it("finds what is new, with the versions that were skipped", () => {
    expect(versions(newSince("0.12.0", "0.13.0", "es"))).toEqual(["0.13.0"]);
    expect(versions(newSince("0.9.3", "0.13.0", "es"))).toEqual(["0.13.0", "0.12.0"]);
    expect(versions(newSince("0.9.3", "0.12.0", "es"))).toEqual(["0.12.0"]);
  });

  it("has nothing new for the same version or an older one", () => {
    expect(newSince("0.13.0", "0.13.0", "es")).toEqual([]);
    expect(newSince("0.13.0", "0.12.0", "es")).toEqual([]);
  });
});
