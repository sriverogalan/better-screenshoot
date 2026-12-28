import { afterEach, describe, expect, it, vi } from "vitest";
import { nextTick, ref } from "vue";
import { withSetup } from "../test-utils/with-setup";
import { useEditorLayout } from "./useEditorLayout";

/** The editor with a capture of this size, in a window that leaves it `host`. */
async function open(width: number, height: number, host = { width: 1000, height: 700 }) {
  const el = document.createElement("div");
  Object.defineProperty(el, "clientWidth", { value: host.width });
  Object.defineProperty(el, "clientHeight", { value: host.height });
  const [view, unmount] = withSetup(() =>
    useEditorLayout(ref(el), ref({ width, height }), ref(null)),
  );
  await nextTick();
  unmounts.push(unmount);
  return view;
}

const unmounts: (() => void)[] = [];
vi.stubGlobal(
  "ResizeObserver",
  class {
    observe() {}
    disconnect() {}
  },
);

describe("useEditorLayout", () => {
  afterEach(() => unmounts.splice(0).forEach((unmount) => unmount()));

  it("gives annotations the same size whatever the height or the window", async () => {
    const units = await Promise.all([
      open(1600, 1000),
      open(1600, 3200),
      open(1600, 3900),
      open(1600, 4100),
      open(1600, 9000),
      open(1600, 3900, { width: 1500, height: 950 }),
    ]);
    expect(new Set(units.map((view) => view.imagePixelsPerPoint())).size).toBe(1);
  });

  it("shows a long page at full width, and all of it when asked", async () => {
    const view = await open(1600, 9000);
    expect(view.fit.value).toBe("width");
    view.fitView("whole");
    expect(view.fit.value).toBe("whole");
    expect(view.displayLayout.value.displayH).toBeLessThan(700);

    view.zoomToPercent(50);
    expect(view.fit.value).toBeNull();
    expect(view.displayLayout.value.zoomPercent).toBe(50);
  });

  it("can be zoomed out by hand until a very long page is whole", async () => {
    const view = await open(1600, 20000);
    view.zoomTo(0.0001);
    expect(view.displayLayout.value.displayH).toBeLessThan(700);
  });
});
