import { isTauri } from "@tauri-apps/api/core";

export function downloadJsonFile(filename: string, value: unknown) {
  return saveExport(new Blob([JSON.stringify(value, null, 2)], { type: "application/json" }), filename);
}

/** Returns the saved filename, or null when the user cancels the native dialog. */
export async function saveExport(blob: Blob, filename: string): Promise<string | null> {
  if (isTauri()) {
    const [{ save }, { writeFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const extension = filename.split(".").pop() ?? "";
    const path = await save({
      defaultPath: filename,
      filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
    });
    if (path === null) return null;
    await writeFile(path, new Uint8Array(await blob.arrayBuffer()));
    return path.split(/[\\/]/).pop() || filename;
  }

  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.hidden = true;
  document.body.appendChild(anchor);
  try {
    anchor.click();
  } finally {
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1_000);
  }
  return filename;
}
