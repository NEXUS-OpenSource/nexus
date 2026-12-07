export type MapMode = "module-1" | "module-2" | "module-3" | "file";

export function readSavedMapMode(
  projectId: string,
  storage?: Pick<Storage, "getItem">,
): MapMode | null;

export function saveMapMode(
  projectId: string,
  mode: string,
  storage?: Pick<Storage, "setItem">,
): void;

export function shouldApplyAutoMapMode(
  live: boolean,
  manuallySelected: boolean,
): boolean;
