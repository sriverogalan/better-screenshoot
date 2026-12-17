import { getCurrentScope, onScopeDispose, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen } from "@tauri-apps/api/event";
import {
  getCaptureStatus,
  openScreenRecordingSettings,
  requestScreenCapturePermission,
} from "../lib/tauri";
import { describeError, translateMessageCode } from "../i18n/resolveError";
import { useCapturePermissionRepair } from "./useCapturePermissionRepair";
import {
  deriveCapturePermissionPresentation,
  type CapturePermissionPresentation,
} from "../lib/permission-presentation";

/**
 * Builds the human-readable permission message for a given messageCode.
 * The dev-binary hint is appended ONLY when messageCode is 'macosPermissionRequired'
 * (i.e. TCC has NOT been granted). This satisfies spec PD-3.
 *
 * Exported as a pure function so it can be tested independently of Vue/i18n infrastructure.
 */
export function buildPermissionMessage(
  messageCode: string,
  translate: (key: string) => string,
): string {
  let message = translate(messageCode);
  if (messageCode === "macosPermissionRequired") {
    message += translate("macosDevBinaryHint");
  }
  return message;
}

export function useCapturePermissions() {
  const { t } = useI18n();
  const permissionMessage = ref<string | null>(null);
  const devBinaryPath = ref<string | null>(null);
  const permissionPresentation = ref<CapturePermissionPresentation | null>(null);
  const { repairState, repair, restartApp } = useCapturePermissionRepair();

  async function checkPermissions() {
    try {
      const status = await getCaptureStatus();
      const presentation = deriveCapturePermissionPresentation(status);
      permissionPresentation.value = presentation;

      if (presentation.showPermissionRequest || presentation.showRepairAction) {
        let message = translateMessageCode(
          t,
          presentation.messageCode,
          presentation.messageParams ?? undefined,
        );
        if (presentation.messageCode === "macosPermissionRequired") {
          message += t("errors.macosDevBinaryHint");
        }
        permissionMessage.value = message;
        devBinaryPath.value = presentation.devBinaryPath;
      } else {
        permissionMessage.value = null;
        devBinaryPath.value = null;
      }
    } catch (err) {
      permissionMessage.value = describeError(t, err, "errors.checkPermissionsFailed");
    }
  }

  /** macOS only shows its prompt once per run, so System Settings opens as well. */
  async function requestPermission() {
    const granted = await requestScreenCapturePermission().catch(() => false);
    if (!granted) await openScreenRecordingSettings().catch(() => undefined);
    await checkPermissions();
  }

  async function repairPermission() {
    try {
      await repair();
    } catch (err) {
      permissionMessage.value = describeError(
        t,
        err,
        "errors.repairScreenRecordingPermissionFailed",
      );
    }
  }

  // The answer changes outside the app: the user comes back from System Settings, or a
  // capture is turned down while this view is already open.
  if (getCurrentScope()) {
    const recheck = () => void checkPermissions();
    window.addEventListener("focus", recheck);
    const unlisten = listen("capture-error", recheck);
    onScopeDispose(() => {
      window.removeEventListener("focus", recheck);
      void unlisten.then((stop) => stop());
    });
  }

  return {
    permissionMessage,
    devBinaryPath,
    permissionPresentation,
    checkPermissions,
    requestPermission,
    repairState,
    repairPermission,
    restartApp,
  };
}
