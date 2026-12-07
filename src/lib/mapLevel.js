export const MAP_MODES = ["module-1", "module-2", "module-3", "file"];

export function readSavedMapMode(projectId, storage) {
  try {
    const target = storage ?? globalThis.localStorage;
    const saved = target.getItem(`nexus.map.level.${projectId}`);
    return MAP_MODES.includes(saved) ? saved : null;
  } catch {
    return null;
  }
}

export function saveMapMode(projectId, mode, storage) {
  try {
    const target = storage ?? globalThis.localStorage;
    target.setItem(`nexus.map.level.${projectId}`, mode);
  } catch {
    // Storage may be unavailable.
  }
}

export function shouldApplyAutoMapMode(live, manuallySelected) {
  return live && !manuallySelected;
}
