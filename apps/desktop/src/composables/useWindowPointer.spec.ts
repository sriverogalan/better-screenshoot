import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { withSetup } from "../test-utils/with-setup";
import { pointerIsOver, useWindowPointer } from "./useWindowPointer";

const api = vi.hoisted(() => ({ setPointerShape: vi.fn() }));
const appWindow = vi.hoisted(() => ({
  label: "thumbnail-1",
  handler: null as null | ((event: { payload: [number, number] | null }) => void),
  stop: vi.fn(),
}));

vi.mock("../lib/tauri", () => api);
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    label: appWindow.label,
    listen: async (_name: string, handler: typeof appWindow.handler) => {
      appWindow.handler = handler;
      return appWindow.stop;
    },
  }),
}));

const move = (point: [number, number] | null) => appWindow.handler!({ payload: point });

describe("useWindowPointer", () => {
  let unmount: () => void = () => {};

  beforeEach(() => {
    vi.clearAllMocks();
    appWindow.handler = null;
    document.body.innerHTML = '<button style="cursor: pointer">Copy</button>';
    // jsdom has no layout: the button is the left half.
    document.elementFromPoint = (x) =>
      x < 50 ? document.querySelector("button") : document.body;
  });
  afterEach(() => unmount());

  it("asks macOS for the hand over a button, once, and for the arrow outside of it", () => {
    [, unmount] = withSetup(() => useWindowPointer());
    move([10, 10]);
    move([20, 10]);
    expect(api.setPointerShape.mock.calls).toEqual([["pointer"]]);
    expect(pointerIsOver.value).toBe(true);

    move([80, 10]);
    expect(api.setPointerShape).toHaveBeenCalledTimes(2);
    expect(api.setPointerShape).not.toHaveBeenLastCalledWith("pointer");
  });

  it("asks again when the pointer comes back", () => {
    [, unmount] = withSetup(() => useWindowPointer());
    move([10, 10]);
    move(null);
    expect(pointerIsOver.value).toBe(false);
    move([10, 10]);
    expect(api.setPointerShape).toHaveBeenCalledTimes(2);
  });

  it("leaves ordinary windows to the webview", () => {
    appWindow.label = "editor";
    [, unmount] = withSetup(() => useWindowPointer());
    expect(appWindow.handler).toBeNull();
    appWindow.label = "thumbnail-1";
  });
});
