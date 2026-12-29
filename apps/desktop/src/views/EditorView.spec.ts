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
import TextSelectionLayer from "../components/editor/TextSelectionLayer.vue";
import { i18n } from "../i18n/index";
import {
  closeEditorWindow,
  copyCaptureFile,
  copyEditedImage,
  copyTextToClipboard,
  extractText,
  getSettings,
  pinCapture,
  pinCaptureData,
  saveAsNewCapture,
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

/** Another capture is taken while the editor is open. */
async function arrives(next: SavedCapture) {
  vi.mocked(takePendingCapture).mockResolvedValueOnce(next).mockResolvedValue(null);
  holder.listeners["editor-load"]();
  await flushPromises();
}

function shownId(): string | undefined {
  return vi.mocked(loadCaptureImage).mock.calls.at(-1)?.[0].id;
}

const t = (key: string) => i18n.global.t(key);

describe("EditorView: a new capture over unsaved edits", () => {
  it("keeps the current capture when its edits cannot be saved, and opens the new one later", async () => {
    await open(makeCapture());
    crop();
    vi.mocked(saveEditedImage).mockRejectedValueOnce(new Error("disk gone"));

    await arrives(makeCapture({ id: "c2", file_path: "/captures/c2.png" }));

    expect(shownId()).toBe("c1");
    expect(holder.history!.crop.value).not.toBeNull();
    expect(wrapper!.text()).toContain(t("editor.nextCaptureWaiting"));
    expect(closeEditorWindow).not.toHaveBeenCalled();

    // Saving it now works: the new capture takes its place instead of the window closing.
    command("s");
    await flushPromises();

    expect(savedWidths()).toEqual([CROP_WIDTH, CROP_WIDTH]);
    expect(shownId()).toBe("c2");
    expect(closeEditorWindow).not.toHaveBeenCalled();
    expect(wrapper!.text()).not.toContain(t("editor.nextCaptureWaiting"));
  });

  it("opens the waiting capture when the current one is closed without saving", async () => {
    await open(makeCapture());
    crop();
    vi.mocked(saveEditedImage).mockRejectedValueOnce(new Error("disk gone"));
    await arrives(makeCapture({ id: "c2", file_path: "/captures/c2.png" }));

    press("Escape");
    await flushPromises();
    // The dialog is teleported to the body.
    const discard = Array.from(document.body.querySelectorAll("button")).find(
      (button) => button.textContent?.trim() === t("editor.closeDialog.discard"),
    );
    discard!.click();
    await flushPromises();

    expect(shownId()).toBe("c2");
    expect(closeEditorWindow).not.toHaveBeenCalled();
  });

  it("saves the edits of a library capture as a new capture, without touching its file", async () => {
    await open(makeCapture({ fresh: false }));
    crop();

    await arrives(makeCapture({ id: "c2", file_path: "/captures/c2.png" }));

    expect(saveEditedImage).not.toHaveBeenCalled();
    expect(vi.mocked(saveAsNewCapture).mock.calls.map(([png]) => png[0])).toEqual([CROP_WIDTH]);
    expect(shownId()).toBe("c2");
    expect(wrapper!.text()).toContain(t("editor.keptAsNewCapture"));
  });

  it("saves the edits of a capture just taken over its own file", async () => {
    await open(makeCapture());
    crop();

    await arrives(makeCapture({ id: "c2", file_path: "/captures/c2.png" }));

    expect(savedWidths()).toEqual([CROP_WIDTH]);
    expect(vi.mocked(saveEditedImage).mock.calls[0][0]).toBe("c1");
    expect(saveAsNewCapture).not.toHaveBeenCalled();
    expect(shownId()).toBe("c2");
  });
});

describe("EditorView: a capture that is not in the library", () => {
  const unsaved = () => makeCapture({ in_library: false, file_path: "/cache/c1.png" });

  it("says it is not saved and asks before closing when saving it automatically failed", async () => {
    vi.mocked(getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS, auto_save: true });
    await open(unsaved());

    expect(wrapper!.text()).toContain(t("editor.notSaved"));

    press("Escape");
    await flushPromises();

    expect(closeEditorWindow).not.toHaveBeenCalled();
    expect(document.body.textContent).toContain(t("editor.closeDialog.unsavedTitle"));
  });

  it("closes without asking when saving is turned off on purpose", async () => {
    vi.mocked(getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS, auto_save: false });
    await open(unsaved());

    expect(wrapper!.text()).not.toContain(t("editor.notSaved"));

    press("Escape");
    await flushPromises();

    expect(closeEditorWindow).toHaveBeenCalled();
  });

  it("keeps it on screen when another capture arrives and it still cannot be saved", async () => {
    vi.mocked(getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS, auto_save: true });
    await open(unsaved());
    vi.mocked(saveEditedImage).mockRejectedValueOnce(new Error("disk gone"));

    await arrives(makeCapture({ id: "c2", file_path: "/captures/c2.png" }));

    expect(shownId()).toBe("c1");
    expect(wrapper!.text()).toContain(t("editor.nextCaptureWaiting"));
  });
});

/** Esc typed inside the dialog, where the keyboard focus is. */
function escapeInDialog() {
  document.activeElement!.dispatchEvent(
    new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
  );
}

describe("EditorView: Esc in its dialogs", () => {
  it("Esc in the save dialog closes the dialog and leaves the editor open", async () => {
    await open(makeCapture());
    crop();
    press("Escape");
    await flushPromises();
    expect(document.body.textContent).toContain(t("editor.closeDialog.title"));
    expect(document.activeElement?.textContent?.trim()).toBe(t("editor.save"));

    escapeInDialog();
    await flushPromises();

    expect(document.body.textContent).not.toContain(t("editor.closeDialog.title"));
    expect(closeEditorWindow).not.toHaveBeenCalled();
  });

  it("Esc in the delete dialog cancels the delete and leaves the editor open", async () => {
    await open(makeCapture({ fresh: false }));
    await wrapper!.find(`button[aria-label="${t("editor.delete")}"]`).trigger("click");
    await flushPromises();
    expect(document.body.textContent).toContain(t("editor.deleteDialog.title"));
    expect(document.activeElement?.textContent?.trim()).toBe(t("common.cancel"));

    escapeInDialog();
    await flushPromises();

    expect(document.body.textContent).not.toContain(t("editor.deleteDialog.title"));
    expect(closeEditorWindow).not.toHaveBeenCalled();
  });

  it("says the whole capture is at stake when it has edits and is not saved", async () => {
    vi.mocked(getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS, auto_save: true });
    await open(makeCapture({ in_library: false }));
    crop();
    press("Escape");
    await flushPromises();

    expect(document.body.textContent).toContain(t("editor.closeDialog.unsavedTitle"));
  });
});

describe("EditorView: captures waiting their turn", () => {
  it("shows the oldest waiting capture first", async () => {
    await open(makeCapture({ fresh: false }));
    crop();
    vi.mocked(saveAsNewCapture).mockRejectedValueOnce(new Error("disk gone"));
    await arrives(makeCapture({ id: "c2", file_path: "/captures/c2.png" }));
    expect(shownId()).toBe("c1");

    // The edits go away, then a third capture comes in.
    command("z");
    await flushPromises();
    await arrives(makeCapture({ id: "c3", file_path: "/captures/c3.png" }));
    expect(shownId()).toBe("c2");

    press("Escape");
    await flushPromises();
    expect(shownId()).toBe("c3");
  });
});

describe("EditorView: picking text", () => {
  const word = (text: string, x: number, y: number) => ({ text, x, y, width: 0.2, height: 0.1 });
  const found = {
    text: "hola mundo\nadiós",
    lines: [
      { paragraph_start: true, words: [word("hola", 0, 0), word("mundo", 0.3, 0)] },
      { paragraph_start: false, words: [word("adiós", 0, 0.5)] },
    ],
  };
  const layer = () => wrapper!.findComponent(TextSelectionLayer);
  const button = (key: string) => wrapper!.find(`button[aria-label="${t(key)}"]`);

  async function startPicking() {
    await button("editor.selectText").trigger("click");
    await flushPromises();
  }

  beforeEach(() => {
    vi.mocked(extractText).mockResolvedValue(found);
  });

  it("marks the text without copying it, and reads only what is visible", async () => {
    await open(makeCapture());
    crop();
    await startPicking();

    expect(vi.mocked(extractText).mock.calls.map(([png]) => png[0])).toEqual([CROP_WIDTH]);
    expect(layer().exists()).toBe(true);
    expect(copyTextToClipboard).not.toHaveBeenCalled();
  });

  it("copies everything with ⌘C, or only what is picked", async () => {
    await open(makeCapture());
    await startPicking();

    command("c");
    await flushPromises();
    layer().vm.$emit("update:modelValue", [
      { start: 0, end: 0 },
      { start: 2, end: 2 },
    ]);
    await flushPromises();
    command("c");
    await flushPromises();

    expect(vi.mocked(copyTextToClipboard).mock.calls).toEqual([[found.text], ["hola\nadiós"]]);
    expect(copyCaptureFile).not.toHaveBeenCalled();
    expect(layer().exists()).toBe(true);
  });

  it("nothing can be edited or saved meanwhile", async () => {
    await open(makeCapture());
    crop();
    await startPicking();

    const rail = wrapper!.findComponent({ name: "EditorToolRail" });
    const tool = rail.props("activeTool");
    command("z");
    command("s");
    for (const key of ["v", "r", "t"]) press(key);
    await flushPromises();

    expect(holder.history!.crop.value).not.toBeNull();
    expect(saveEditedImage).not.toHaveBeenCalled();
    expect(rail.attributes("inert")).toBeDefined();
    expect(rail.props("activeTool")).toBe(tool);
    expect(button("editor.pin").exists()).toBe(false);
  });

  it("Escape goes back to editing before it closes the editor", async () => {
    await open(makeCapture());
    await startPicking();

    press("Escape");
    await flushPromises();
    expect(layer().exists()).toBe(false);
    expect(closeEditorWindow).not.toHaveBeenCalled();

    press("Escape");
    await flushPromises();
    expect(closeEditorWindow).toHaveBeenCalled();
  });

  it("says so when there is no text", async () => {
    vi.mocked(extractText).mockResolvedValue({ text: "", lines: [] });
    await open(makeCapture());
    await startPicking();

    expect(layer().exists()).toBe(false);
    expect(wrapper!.text()).toContain(t("editor.ocrEmpty"));
  });

  it("leaves the text when another capture arrives", async () => {
    await open(makeCapture());
    await startPicking();
    await arrives(makeCapture({ id: "c2" }));

    expect(shownId()).toBe("c2");
    expect(layer().exists()).toBe(false);
  });

  it.each(["another capture", "Escape"])("drops a reading overtaken by %s", async (what) => {
    let finish!: (value: typeof found) => void;
    vi.mocked(extractText).mockReturnValue(new Promise((resolve) => (finish = resolve)));
    await open(makeCapture());
    await startPicking();
    expect(wrapper!.text()).toContain(t("editor.ocrReading"));

    if (what === "Escape") press("Escape");
    else await arrives(makeCapture({ id: "c2" }));
    finish(found);
    await flushPromises();

    expect(layer().exists()).toBe(false);
    expect(wrapper!.text()).not.toContain(t("editor.ocrReading"));
    expect(closeEditorWindow).not.toHaveBeenCalled();
  });
});
