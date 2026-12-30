import type { AppLocale } from "@better-screenshoot/shared-types";

export interface ReleaseNotes {
  version: string;
  changes: string[];
}

/** The same files the release is published with: English at the top, a folder per translation. */
const files = import.meta.glob<string>("../../../../docs/release-notes/**/*.md", {
  query: "?raw",
  import: "default",
  eager: true,
});

const LANGUAGES: AppLocale[] = ["en", "es", "fr", "de", "pt", "it"];

function compareVersions(a: string, b: string): number {
  const [left, right] = [a, b].map((version) => version.split(".").map(Number));
  for (let i = 0; i < 3; i += 1) {
    const difference = (left[i] || 0) - (right[i] || 0);
    if (difference !== 0) return difference;
  }
  return 0;
}

/** One entry per bullet. The comment at the top is for whoever writes the notes. */
export function parseChanges(markdown: string): string[] {
  return markdown
    .replace(/<!--[\s\S]*?-->/g, "")
    .split("\n")
    .filter((line) => line.startsWith("- "))
    .map((line) => line.slice(2).trim());
}

const notes = new Map<string, Partial<Record<AppLocale, string[]>>>();
for (const [path, text] of Object.entries(files)) {
  const match = path.match(/release-notes\/(?:([a-z]{2})\/)?(\d+\.\d+\.\d+)\.md$/);
  if (!match) continue;
  const [, language = "en", version] = match;
  notes.set(version, { ...notes.get(version), [language]: parseChanges(text) });
}

/**
 * What changed in each version, newest first. Versions from before the notes were translated
 * are left out, so everyone reads the same list in their own language.
 */
export function releaseNotes(locale: AppLocale): ReleaseNotes[] {
  return [...notes]
    .filter(([, byLanguage]) => LANGUAGES.every((language) => byLanguage[language]?.length))
    .map(([version, byLanguage]) => ({ version, changes: byLanguage[locale] ?? [] }))
    .sort((a, b) => compareVersions(b.version, a.version));
}

/** What someone who comes from `previous` has not seen, up to the version that runs now. */
export function newSince(previous: string, current: string, locale: AppLocale): ReleaseNotes[] {
  return releaseNotes(locale).filter(
    ({ version }) =>
      compareVersions(version, previous) > 0 && compareVersions(version, current) <= 0,
  );
}
