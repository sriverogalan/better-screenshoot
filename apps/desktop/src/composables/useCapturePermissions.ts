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
 * Builds the permission message for a given messageCode. The hint about the development
 * binary is added only when the permission is missing and the backend sent a binary path,
 * which only a development build does.
 */
export function buildPermissionMessage(
  messageCode: string,
  devBinaryPath: string | null,
  translate: (key: string) => string,
): string {
  let message = translate(messageCode);
  if (messageCode === "macosPermissionRequired" && devBinaryPath) {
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
        permissionMessage.value = buildPermissionMessage(
          presentation.messageCode,
          presentation.devBinaryPath,
          (key) =>
            key === "macosDevBinaryHint"
              ? t("errors.macosDevBinaryHint")
              : translateMessageCode(t, key, presentation.messageParams ?? undefined),
        );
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
