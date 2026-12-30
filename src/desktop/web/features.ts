import { invoke, type InvokeArgs } from "@tauri-apps/api/core";
import type {
  ExternalHttpRequest,
  ExternalHttpResponse,
  Features,
} from "hogvaults-frontend/src/features";
import "./webview";

export const features: Features = {
  persistentNodes: false,
  savedConnections: {
    names: () => command("saved_connection_names"),
    read: (name) => command("saved_connection", { name }),
    save: (connection) => command("save_connection", { connection }),
    forget: (name) => command("forget_saved_connection", { name }),
  },
  externalHttp: {
    send: (request: ExternalHttpRequest) =>
      command<ExternalHttpResponse>("send_external_request", { request }),
  },
  saveFile: (fileName, content) => command("export_vault", { fileName, content }),
};

// Tauri commands reject with plain strings, while the frontend shows Error messages.
async function command<T>(name: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(name, args);
  } catch (error) {
    throw new Error(String(error));
  }
}
