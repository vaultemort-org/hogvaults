export type SavedConnection = {
  name: string;
  token: string;
  peers: string[];
};

export type SavedConnections = {
  names: () => Promise<string[]>;
  read: (name: string) => Promise<SavedConnection>;
  save: (connection: SavedConnection) => Promise<void>;
  forget: (name: string) => Promise<void>;
};

export type Features = {
  persistentNodes: boolean;
  savedConnections: SavedConnections | null;
  saveFile: (fileName: string, content: string) => Promise<boolean>;
};

// Other builds can swap this module at build time to turn features on or off.
export const features: Features = {
  persistentNodes: true,
  savedConnections: null,
  saveFile: downloadFile,
};

async function downloadFile(fileName: string, content: string) {
  const blob = new Blob([content], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);

  return true;
}
