/**
 * The onboarding step the user reached. macOS often restarts the app when Screen Recording
 * is allowed, and without this the setup would start again from the welcome screen.
 */
const KEY = "better-screenshoot.onboarding-step";

function storage(): Storage | null {
  try {
    return window.localStorage ?? null;
  } catch {
    return null;
  }
}

export function readOnboardingStep(totalSteps: number): number {
  const saved = Number(storage()?.getItem(KEY));
  return Number.isInteger(saved) && saved >= 1 && saved <= totalSteps ? saved : 1;
}

export function saveOnboardingStep(step: number) {
  try {
    storage()?.setItem(KEY, String(step));
  } catch {
    // Without storage the setup simply starts from the beginning next time.
  }
}

export function clearOnboardingStep() {
  try {
    storage()?.removeItem(KEY);
  } catch {
    // Nothing to clear.
  }
}
