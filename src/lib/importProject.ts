import { api, type Project } from "./api";

/** Ask the user for a folder and import it. Resolves to null if they cancel. */
export async function importProject(): Promise<Project | null> {
  // The dialog opens in the core, so the webview never chooses which folder is imported.
  return api.importProject();
}
