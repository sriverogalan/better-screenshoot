import { describe, expect, it, vi } from "vitest";
import { useFileDrag } from "./useFileDrag";

const at = (x: number, y: number, buttons = 1, button = 0) =>
  ({ clientX: x, clientY: y, buttons, button }) as PointerEvent;

describe("useFileDrag", () => {
  it("starts once the mouse has moved with the button down", () => {
    const start = vi.fn();
    const on = useFileDrag(start);
    on.pointerdown(at(10, 10));
    on.pointermove(at(12, 10));
    expect(start).not.toHaveBeenCalled();
    on.pointermove(at(16, 10));
    on.pointermove(at(40, 10));
    expect(start).toHaveBeenCalledOnce();
  });

  it("leaves clicks, other buttons and plain movement alone", () => {
    const start = vi.fn();
    const on = useFileDrag(start);
    on.pointermove(at(50, 50, 0));
    on.pointerdown(at(10, 10));
    on.pointerup();
    on.pointermove(at(50, 50));
    on.pointerdown(at(10, 10, 2, 2));
    on.pointermove(at(50, 50, 2));
    // Released outside the element: the button is up when the mouse comes back.
    on.pointerdown(at(10, 10));
    on.pointermove(at(50, 50, 0));
    on.pointermove(at(90, 90));
    expect(start).not.toHaveBeenCalled();
  });

  it("never lets the page start a drag of its own", () => {
    const event = { preventDefault: vi.fn() } as unknown as Event;
    useFileDrag(vi.fn()).dragstart(event);
    expect(event.preventDefault).toHaveBeenCalled();
  });
});
