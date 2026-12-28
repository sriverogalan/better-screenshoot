import { afterEach, describe, expect, it, vi } from "vitest";
import { defineComponent, h, nextTick, ref } from "vue";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import AppDialog from "./AppDialog.vue";
import AppButton from "./AppButton.vue";
import { useEditorShortcuts } from "../../composables/useEditorShortcuts";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({
  emit: vi.fn(),
  listen: vi.fn().mockResolvedValue(() => {}),
}));

function pressKey(target: Element, key: string, init: KeyboardEventInit = {}) {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event;
}

function focused(): string | null {
  return (document.activeElement as HTMLElement | null)?.textContent?.trim() ?? null;
}

/** The editor, as far as the keyboard goes: its shortcuts on the window and a dialog. */
const EditorLike = defineComponent({
  props: { kind: { type: String, default: "close" } },
  setup(props) {
    const dialog = ref(false);
    const escape = vi.fn();
    useEditorShortcuts({
      undo: vi.fn(),
      redo: vi.fn(),
      deleteSelected: vi.fn(),
      escape,
      setTool: vi.fn(),
      copy: vi.fn(),
      save: vi.fn(),
      saveAs: vi.fn(),
      copyText: vi.fn(),
      pin: vi.fn(),
      deleteCapture: vi.fn(),
      zoomIn: vi.fn(),
      zoomOut: vi.fn(),
      zoomReset: vi.fn(),
      isBlocked: () => dialog.value,
    });
    return { dialog, escape, props };
  },
  render() {
    const footer =
      this.props.kind === "close"
        ? () => [
            h(AppButton, { onClick: () => (this.dialog = false) }, () => "Don't save"),
            h(AppButton, { onClick: () => (this.dialog = false) }, () => "Cancel"),
            h(AppButton, { variant: "primary", "data-autofocus": "" }, () => "Save"),
          ]
        : () => [
            h(AppButton, { "data-autofocus": "" }, () => "Cancel"),
            h(AppButton, { variant: "danger" }, () => "Delete"),
          ];
    return h("div", [
      h("button", { id: "opener", onClick: () => (this.dialog = true) }, "Open"),
      h(
        AppDialog,
        { open: this.dialog, title: "Dialog", onClose: () => (this.dialog = false) },
        { footer },
      ),
    ]);
  },
});

let wrapper: VueWrapper | null = null;

afterEach(() => {
  wrapper?.unmount();
  wrapper = null;
  document.body.innerHTML = "";
});

async function openEditorDialog(kind: "close" | "delete") {
  wrapper = mount(EditorLike, { props: { kind }, attachTo: document.body });
  const opener = document.getElementById("opener")!;
  opener.focus();
  opener.click();
  await flushPromises();
  await nextTick();
  return wrapper.vm as unknown as { dialog: boolean; escape: ReturnType<typeof vi.fn> };
}

describe("AppDialog in the editor", () => {
  it("Esc closes the save dialog and the editor does not see it", async () => {
    const vm = await openEditorDialog("close");
    expect(focused()).toBe("Save");

    pressKey(document.activeElement!, "Escape");
    await flushPromises();

    expect(vm.dialog).toBe(false);
    expect(vm.escape).not.toHaveBeenCalled();
  });

  it("Esc cancels the delete dialog without closing the editor", async () => {
    const vm = await openEditorDialog("delete");
    expect(focused()).toBe("Cancel");

    pressKey(document.activeElement!, "Escape");
    await flushPromises();

    expect(vm.dialog).toBe(false);
    expect(vm.escape).not.toHaveBeenCalled();
  });

  it("gives the focus back to what had it before", async () => {
    await openEditorDialog("close");
    pressKey(document.activeElement!, "Escape");
    await flushPromises();

    expect(document.activeElement?.id).toBe("opener");
  });

  it("keeps Tab inside the dialog", async () => {
    await openEditorDialog("close");
    // Save is the last button: Tab goes round to the first.
    const forward = pressKey(document.activeElement!, "Tab");
    expect(forward.defaultPrevented).toBe(true);
    expect(focused()).toBe("Don't save");

    const back = pressKey(document.activeElement!, "Tab", { shiftKey: true });
    expect(back.defaultPrevented).toBe(true);
    expect(focused()).toBe("Save");
  });

  it("lets the editor have Esc again once the dialog is gone", async () => {
    const vm = await openEditorDialog("close");
    pressKey(document.activeElement!, "Escape");
    await flushPromises();

    pressKey(document.body, "Escape");
    expect(vm.escape).toHaveBeenCalledTimes(1);
  });
});

describe("AppDialog", () => {
  it("focuses its field first and closes with Esc typed in it, like the tag editor", async () => {
    const onClose = vi.fn();
    wrapper = mount(AppDialog, {
      props: { open: false, title: "Tags", onClose },
      slots: { default: () => h("input", { id: "tag" }) },
      attachTo: document.body,
    });
    await wrapper.setProps({ open: true });
    await flushPromises();
    expect(document.activeElement?.id).toBe("tag");

    pressKey(document.activeElement!, "Escape");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("does not close while busy, and still keeps Esc from the view underneath", async () => {
    const onClose = vi.fn();
    const below = vi.fn();
    window.addEventListener("keydown", below);
    wrapper = mount(AppDialog, {
      props: { open: true, busy: true, title: "Repair", onClose },
      attachTo: document.body,
    });
    await flushPromises();

    pressKey(document.activeElement!, "Escape");
    window.removeEventListener("keydown", below);

    expect(onClose).not.toHaveBeenCalled();
    expect(below).not.toHaveBeenCalled();
  });

  it("only the newest of two open dialogs answers Esc", async () => {
    const first = vi.fn();
    const second = vi.fn();
    const Both = defineComponent({
      setup() {
        const showSecond = ref(false);
        return { showSecond };
      },
      render() {
        return h("div", [
          h(AppDialog, { open: true, title: "First", onClose: first }),
          h(AppDialog, { open: this.showSecond, title: "Second", onClose: second }),
        ]);
      },
    });
    wrapper = mount(Both, { attachTo: document.body });
    await flushPromises();
    (wrapper.vm as unknown as { showSecond: boolean }).showSecond = true;
    await flushPromises();

    pressKey(document.activeElement!, "Escape");
    expect(second).toHaveBeenCalledTimes(1);
    expect(first).not.toHaveBeenCalled();
  });
});

describe("Settings dialogs", () => {
  it("the system screenshot dialog still closes with Esc", async () => {
    const { i18n } = await import("../../i18n/index");
    const { default: SystemScreenshotPermissionDialog } = await import(
      "../settings/SystemScreenshotPermissionDialog.vue"
    );
    const onClose = vi.fn();
    wrapper = mount(SystemScreenshotPermissionDialog, {
      props: { open: false, busy: false, shortcuts: [], onClose },
      global: { plugins: [i18n] },
      attachTo: document.body,
    });
    await wrapper.setProps({ open: true });
    await flushPromises();

    pressKey(document.activeElement!, "Escape");
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
