import { describe, expect, it } from "vitest";
import { buildPermissionMessage } from "./useCapturePermissions";

const DEV_BINARY = "/repo/target/debug/better-screenshoot";

describe("buildPermissionMessage", () => {
  const translate = (key: string) => {
    const map: Record<string, string> = {
      "macosPermissionRequired": "macOS does not allow screen capture.",
      "macosPermissionGrantedNoDisplays": "Screen Recording allowed but no displays found.",
      "displaysDetected": "Display detected.",
      "macosDevBinaryHint": " Also authorize the dev binary.",
    };
    return map[key] ?? key;
  };

  it("appends dev binary hint only when messageCode is macosPermissionRequired", () => {
    const result = buildPermissionMessage("macosPermissionRequired", DEV_BINARY, translate);
    expect(result).toContain("Also authorize the dev binary.");
  });

  it("leaves the dev binary hint out of a published build, which sends no path", () => {
    const result = buildPermissionMessage("macosPermissionRequired", null, translate);
    expect(result).toBe("macOS does not allow screen capture.");
  });

  it("does NOT append dev binary hint when messageCode is macosPermissionGrantedNoDisplays", () => {
    const result = buildPermissionMessage("macosPermissionGrantedNoDisplays", DEV_BINARY, translate);
    expect(result).not.toContain("Also authorize the dev binary.");
    expect(result).toContain("Screen Recording allowed but no displays found.");
  });

  it("does NOT append dev binary hint when messageCode is displaysDetected", () => {
    const result = buildPermissionMessage("displaysDetected", DEV_BINARY, translate);
    expect(result).not.toContain("Also authorize the dev binary.");
  });
});
