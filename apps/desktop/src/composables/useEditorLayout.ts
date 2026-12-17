import { computed, onUnmounted, ref, watch, type Ref } from "vue";
import type { DisplayLayout, ImageRect } from "../lib/editor/types";
import {
  MAX_ZOOM,
  computeDisplayLayout,
  fitScale,
  type PointerPosition,
} from "../lib/editor/utils";

/** Where the capture is drawn: fitted to the window until the user zooms or scrolls. */
export function useEditorLayout(
  canvasHost: Ref<HTMLElement | null>,
  imageNatural: Ref<{ width: number; height: number }>,
  crop: Ref<ImageRect | null>,
) {
  const hostSize = ref({ width: 0, height: 0 });
  const zoom = ref<number | null>(null);
  const pan = ref<PointerPosition | null>(null);

  const pixelRatio = () => window.devicePixelRatio || 1;

  const sourceRect = computed<ImageRect>(() => {
    const { width, height } = imageNatural.value;
    return crop.value ?? { x: 0, y: 0, width: width || 1, height: height || 1 };
  });

  const displayLayout = computed<DisplayLayout>(() =>
    computeDisplayLayout({
      source: sourceRect.value,
      host: hostSize.value,
      pixelRatio: pixelRatio(),
      zoom: zoom.value,
      pan: pan.value,
    }),
  );

  const isFitted = computed(() => zoom.value === null);

  /** Image pixels per screen point when the whole capture is in view. */
  function imagePixelsPerPoint(): number {
    const { width, height } = imageNatural.value;
    if (!width || !height) return 1;
    return 1 / fitScale({ width, height }, hostSize.value, pixelRatio());
  }

  function measureHost() {
    const el = canvasHost.value;
    // A hidden window measures zero; the last real size is a better guess.
    if (!el || !el.clientWidth || !el.clientHeight) return;
    hostSize.value = { width: el.clientWidth, height: el.clientHeight };
  }

  /** Zooms to `scale` keeping the image still under `anchor`, the centre by default. */
  function zoomTo(scale: number, anchor?: PointerPosition) {
    const { width, height } = hostSize.value;
    const at = anchor ?? { x: width / 2, y: height / 2 };
    const before = displayLayout.value;
    const fitted = fitScale(sourceRect.value, hostSize.value, pixelRatio());
    const next = Math.min(Math.max(scale, Math.min(fitted, 0.1)), MAX_ZOOM);
    const factor = next / before.scale;
    zoom.value = next;
    pan.value = {
      x: at.x - (at.x - before.offsetX) * factor,
      y: at.y - (at.y - before.offsetY) * factor,
    };
  }

  function zoomBy(factor: number, anchor?: PointerPosition) {
    zoomTo(displayLayout.value.scale * factor, anchor);
  }

  function resetView() {
    zoom.value = null;
    pan.value = null;
  }

  function panBy(dx: number, dy: number) {
    const { offsetX, offsetY } = displayLayout.value;
    pan.value = { x: offsetX + dx, y: offsetY + dy };
  }

  watch([imageNatural, crop], resetView);

  let observer: ResizeObserver | undefined;
  watch(
    canvasHost,
    (el) => {
      observer?.disconnect();
      if (!el) return;
      observer = new ResizeObserver(measureHost);
      observer.observe(el);
      measureHost();
    },
    { immediate: true, flush: "post" },
  );
  onUnmounted(() => observer?.disconnect());

  return {
    sourceRect,
    displayLayout,
    isFitted,
    imagePixelsPerPoint,
    zoomTo,
    zoomBy,
    resetView,
    panBy,
  };
}
