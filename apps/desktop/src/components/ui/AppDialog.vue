<script lang="ts">
/** Dialogs open right now, newest last. Only the newest one answers the keyboard. */
const openDialogs: symbol[] = [];
</script>

<script setup lang="ts">
import { nextTick, onUnmounted, ref, useId, watch } from "vue";

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    description?: string;
    busy?: boolean;
    closeOnOverlay?: boolean;
  }>(),
  {
    description: undefined,
    busy: false,
    closeOnOverlay: true,
  },
);

const emit = defineEmits<{
  close: [];
}>();

const panelRef = ref<HTMLElement | null>(null);
const titleId = useId();
const descriptionId = useId();

const token = Symbol("dialog");
/** What had focus before the dialog opened. It gets it back on close. */
let returnFocusTo: HTMLElement | null = null;

const FOCUSABLE =
  'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])';

function focusableInPanel(): HTMLElement[] {
  return Array.from(panelRef.value?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? []);
}

/** Keeps Tab and Shift+Tab inside the dialog. */
function trapTab(event: KeyboardEvent) {
  const items = focusableInPanel();
  if (items.length === 0) {
    event.preventDefault();
    panelRef.value?.focus();
    return;
  }
  const first = items[0];
  const last = items[items.length - 1];
  const active = document.activeElement as HTMLElement | null;
  const inside = !!active && !!panelRef.value?.contains(active) && active !== panelRef.value;
  if (event.shiftKey && (!inside || active === first)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && (!inside || active === last)) {
    event.preventDefault();
    first.focus();
  }
}

// Listens on the window before anything else does, and keeps Esc to itself, so that the
// view underneath (the editor, for one) does not also react to it.
function onKeydown(event: KeyboardEvent) {
  if (openDialogs[openDialogs.length - 1] !== token) return;
  if (event.key === "Escape") {
    event.stopPropagation();
    event.preventDefault();
    if (!props.busy) emit("close");
  } else if (event.key === "Tab") {
    trapTab(event);
  }
}

function onOverlayClick() {
  if (props.closeOnOverlay && !props.busy) {
    emit("close");
  }
}

function activate() {
  if (openDialogs.includes(token)) return;
  openDialogs.push(token);
  const active = document.activeElement;
  returnFocusTo = active instanceof HTMLElement && active !== document.body ? active : null;
  window.addEventListener("keydown", onKeydown, true);
}

function deactivate() {
  const index = openDialogs.indexOf(token);
  if (index === -1) return;
  openDialogs.splice(index, 1);
  window.removeEventListener("keydown", onKeydown, true);
  if (returnFocusTo?.isConnected) returnFocusTo.focus();
  returnFocusTo = null;
}

watch(
  () => props.open,
  async (isOpen) => {
    if (!isOpen) {
      deactivate();
      return;
    }
    activate();
    await nextTick();
    // A button marked `data-autofocus` first, then the first field, then the panel.
    const panel = panelRef.value;
    const target =
      panel?.querySelector<HTMLElement>("[data-autofocus]:not([disabled])") ??
      panel?.querySelector<HTMLElement>("input:not([disabled])") ??
      panel;
    target?.focus();
  },
  { immediate: true },
);

onUnmounted(deactivate);
</script>

<template>
  <Teleport to="body">
    <Transition
      enter-active-class="transition duration-200 ease-out"
      enter-from-class="opacity-0"
      leave-active-class="transition duration-150 ease-in"
      leave-to-class="opacity-0"
    >
      <div
        v-if="open"
        class="fixed inset-0 z-50 flex items-start justify-center bg-black/25 px-4 pt-[12vh]"
        @click.self="onOverlayClick"
      >
        <div
          ref="panelRef"
          role="dialog"
          aria-modal="true"
          tabindex="-1"
          :aria-labelledby="titleId"
          :aria-describedby="description ? descriptionId : undefined"
          class="dialog-panel w-full max-w-[440px] rounded-xl bg-elev p-5 text-fg shadow-popover outline-none"
        >
          <h2 :id="titleId" class="text-title3 font-semibold">
            {{ title }}
          </h2>
          <p
            v-if="description"
            :id="descriptionId"
            class="mt-1.5 text-body text-fg-muted"
          >
            {{ description }}
          </p>

          <div v-if="$slots.default" class="mt-4">
            <slot />
          </div>

          <div
            v-if="$slots.footer"
            class="mt-5 flex flex-wrap justify-end gap-2"
          >
            <slot name="footer" />
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.dialog-panel {
  animation: dialog-in 220ms cubic-bezier(0.16, 1, 0.3, 1);
}

@keyframes dialog-in {
  from {
    opacity: 0;
    transform: scale(0.94) translateY(-6px);
  }
}
</style>
