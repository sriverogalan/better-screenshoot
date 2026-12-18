import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { DEFAULT_SETTINGS } from "@better-screenshoot/shared-types";
import type { SavedCapture } from "../lib/tauri";

const holder = vi.hoisted(() => ({
  // The editor's history, to make edits without drawing on a canvas.
  history: null as null | ReturnType<
    typeof import("../composables/useEditorHistory").useEditorHistory
  >,
  // Listeners the editor registered, by event name.
  listeners: {} as Record<string, () => void>,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  convertFileSrc: (path: string) => `asset://${path}`,
}));
vi.mock("@tauri-apps/api/event", () => ({
  emit: vi.fn(),
  listen: vi.fn(async (name: string, handler: () => void) => {
    holder.listeners[name] = handler;
    return () => {};
  }),
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ revealItemInDir: vi.fn() }));

vi.mock("../lib/tauri", () => ({
  captureFileSrc: (path: string) => `asset://${path}`,
  isGifPath: (path: string) => path.endsWith(".gif"),
  closeEditorWindow: vi.fn(),
  copyCaptureFile: vi.fn(),
  copyEditedImage: vi.fn(),
  copyTextToClipboard: vi.fn(),
  discardCapture: vi.fn(),
  exportEditedImage: vi.fn(),
  extractText: vi.fn(),
  ocrSupported: vi.fn().mockResolvedValue(false),
  pinCapture: vi.fn(),
  pinCaptureData: vi.fn(),
  saveEditedImage: vi.fn(),
  saveAsNewCapture: vi.fn(),
  takePendingCapture: vi.fn(),
  getSettings: vi.fn(),
  updateSettings: vi.fn(),
}));

vi.mock("../lib/load-capture-image", () => ({ loadCaptureImage: vi.fn() }));

// The PNG says which part of the capture it shows: the width of the rectangle drawn.
vi.mock("../lib/editor-export", () => ({
  composeCapture: (_image: unknown, _layer: unknown, _layout: unknown, rect: { width: number }) =>
    rect,
  canvasToPng: async (rect: { width: number }) => new Uint8Array([rect.width]),
}));

vi.mock("../components/editor/EditorCanvas.vue", async () => {
  const { defineComponent, h } = await import("vue");
  return {
    default: defineComponent({
      setup(_, { expose }) {
        expose({ getAnnotationLayer: () => ({}) });
        return () => h("div");
      },
    }),
  };
});

vi.mock("../composables/useEditorHistory", async (importOriginal) => {
  const original = await importOriginal<typeof import("../composables/useEditorHistory")>();
  return {
    ...original,
    useEditorHistory: () => {
      holder.history = original.useEditorHistory();
      return holder.history;
    },
  };
});

import EditorView from "./EditorView.vue";
import { i18n } from "../i18n/index";
import {
  closeEditorWindow,
  copyCaptureFile,
  copyEditedImage,
  getSettings,
  pinCapture,
  pinCaptureData,
  saveEditedImage,
  takePendingCapture,
} from "../lib/tauri";
import { loadCaptureImage } from "../lib/load-capture-image";

const FULL_WIDTH = 100;
const CROP_WIDTH = 10;

function makeCapture(overrides: Partial<SavedCapture> = {}): SavedCapture {
  return {
    id: "c1",
    file_path: "/captures/c1.png",
    width: FULL_WIDTH,
    height: 80,
    created_at: "2026-12-18T10:00:00Z",
    in_library: true,
    fresh: true,
    ...overrides,
  };
}

function imageLoads() {
  vi.mocked(loadCaptureImage).mockResolvedValue({
    element: { naturalWidth: FULL_WIDTH, naturalHeight: 80 } as HTMLImageElement,
    src: "asset://image",
  });
}

function press(key: string, init: KeyboardEventInit = {}) {
  window.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, ...init }));
}

const command = (key: string, init: KeyboardEventInit = {}) => press(key, { metaKey: true, ...init });

function crop() {
  const history = holder.history!;
  history.crop.value = { x: 0, y: 0, width: CROP_WIDTH, height: 10 };
  history.pushHistory();
}

/** Widths of the images handed to `saveEditedImage`, in order. */
function savedWidths(): number[] {
  return vi.mocked(saveEditedImage).mock.calls.map(([, png]) => png[0]);
}

let wrapper: VueWrapper | null = null;

async function open(capture: SavedCapture) {
  vi.mocked(takePendingCapture).mockResolvedValueOnce(capture).mockResolvedValue(null);
  wrapper = mount(EditorView, {
    global: {
      plugins: [i18n],
      stubs: { EditorToolRail: true, EditorStyleBar: true, TextAnnotationEditor: true },
    },
    attachTo: document.body,
  });
  await flushPromises();
}

beforeEach(() => {
  vi.clearAllMocks();
  setActivePinia(createPinia());
  holder.listeners = {};
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  vi.mocked(getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS });
  vi.mocked(saveEditedImage).mockImplementation(async (id) => makeCapture({ id }));
  imageLoads();
});

afterEach(() => {
  wrapper?.unmount();
  wrapper = null;
  document.body.innerHTML = "";
  vi.unstubAllGlobals();
});

describe("EditorView: the file and what is shown", () => {
  it("copy, undo, save leaves the untouched image in the file", async () => {
    await open(makeCapture());
    crop();

    command("c");
    await flushPromises();
    // A capture just taken keeps what was copied.
    expect(savedWidths()).toEqual([CROP_WIDTH]);

    command("z");
    await flushPromises();
    command("s");
    await flushPromises();

    expect(savedWidths()).toEqual([CROP_WIDTH, FULL_WIDTH]);
    expect(closeEditorWindow).toHaveBeenCalled();
  });

  it("after copy and undo, copy sends what is shown, not the file", async () => {
    await open(makeCapture());
    crop();
    command("c");
    await flushPromises();
    command("z");
    await flushPromises();

    command("c");
    await flushPromises();

    expect(copyCaptureFile).not.toHaveBeenCalled();
    expect(vi.mocked(copyEditedImage).mock.calls.map(([png]) => png[0])).toEqual([
      CROP_WIDTH,
      FULL_WIDTH,
    ]);
    // And the file follows, since this capture keeps what was copied.
    expect(savedWidths()).toEqual([CROP_WIDTH, FULL_WIDTH]);
  });

  it("copies the file itself when nothing was changed", async () => {
    await open(makeCapture());
    command("c");
    await flushPromises();

    expect(copyCaptureFile).toHaveBeenCalledWith("/captures/c1.png");
    expect(copyEditedImage).not.toHaveBeenCalled();
  });

  it("pins what is shown after copy and undo", async () => {
    await open(makeCapture());
    crop();
    command("c");
    await flushPromises();
    command("z");
    await flushPromises();

    // The pin button lives in the toolbar.
    const pin = wrapper!.find(`button[aria-label="${i18n.global.t("editor.pin")}"]`);
    await pin.trigger("click");
    await flushPromises();

    expect(pinCapture).not.toHaveBeenCalled();
    expect(vi.mocked(pinCaptureData).mock.calls.map(([png]) => png[0])).toEqual([FULL_WIDTH]);
  });

  it("a capture from the library is not written by a copy", async () => {
    await open(makeCapture({ fresh: false }));
    crop();
    command("c");
    await flushPromises();
    expect(saveEditedImage).not.toHaveBeenCalled();

    // Save writes it, because the file still lacks the crop.
    command("s");
    await flushPromises();
    expect(savedWidths()).toEqual([CROP_WIDTH]);
  });
});

describe("EditorView: before the image has loaded", () => {
  beforeEach(() => {
    vi.mocked(loadCaptureImage).mockReturnValue(new Promise(() => {}));
  });

  it("copies the file with ⌘C", async () => {
    await open(makeCapture());
    command("c");
    await flushPromises();

    expect(copyCaptureFile).toHaveBeenCalledWith("/captures/c1.png");
  });

  it("closes a capture already in the library with ⌘S", async () => {
    await open(makeCapture());
    command("s");
    await flushPromises();

    expect(saveEditedImage).not.toHaveBeenCalled();
    expect(closeEditorWindow).toHaveBeenCalled();
  });

  it("waits for the image to save a capture that is not in the library yet", async () => {
    await open(makeCapture({ in_library: false }));
    command("s");
    await flushPromises();

    expect(saveEditedImage).not.toHaveBeenCalled();
    expect(closeEditorWindow).not.toHaveBeenCalled();
  });
});
