import { invoke } from "@tauri-apps/api/core";

// WebKit rejects hostnames ending with a dot, which iroh uses for its relay URLs.
const NativeWebSocket = window.WebSocket;
window.WebSocket = class extends NativeWebSocket {
  constructor(url: string | URL, protocols?: string | string[]) {
    const address = new URL(url);
    address.hostname = address.hostname.replace(/\.$/, "");
    super(address, protocols);
  }
};

// The WebView ignores links that open a new window, so they go to the default browser.
document.addEventListener("click", (event) => {
  const link = (event.target as Element).closest<HTMLAnchorElement>("a[target=_blank]");
  if (!link) return;

  event.preventDefault();
  void invoke("open_link", { url: link.href });
});
