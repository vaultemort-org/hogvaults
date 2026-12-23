import { CHAPTERS } from "../data/chapters";
import {
  SPECIAL_NODES,
  canIdentityReadSecret,
  getIdentityDisplayName,
  type AppId,
  type FlyApp,
  type IdentityId,
  type VaultSecret,
} from "../data/topology";
import type { DioramaScene } from "../scene/diorama";
import { vaultVersionToHex } from "../scene/materials";
import type { StageHandle } from "../scene/stage";

export function renderCurrentCaption(
  container: HTMLElement,
  activeIndex: number,
  actionLabel: string | null,
  onAction: () => void,
): void {
  const chapter = CHAPTERS[activeIndex];

  let buttonHtml = "";
  if (actionLabel !== null) {
    buttonHtml = `<button class="action-btn" type="button" data-focus-action>${escapeHtml(actionLabel)}</button>`;
  }

  container.innerHTML = `
    <div class="story-line">
      <span class="story-num">${escapeHtml(chapter.tag)}</span>
      <span>${escapeHtml(chapter.comment)}</span>
    </div>
    ${buttonHtml}
  `;

  const actionButton = container.querySelector<HTMLButtonElement>("[data-focus-action]");
  if (actionButton) {
    actionButton.addEventListener("click", onAction);
  }
}

export function renderSlackAlert(
  container: HTMLElement,
  machineId: string | null,
  reporterPeer: string,
): void {
  if (machineId === null) {
    container.classList.add("is-hidden");
    return;
  }

  container.innerHTML = `
    <div class="slack-top">
      <span class="slack-brand">
        <span class="slack-hash">#</span>
        Slack · #ops-alerts
      </span>
      <span class="slack-time">just now</span>
    </div>
    <p class="slack-message"><strong>Machine offline:</strong> <code>${escapeHtml(machineId)}</code> stopped responding to the mesh.</p>
    <div class="slack-meta">Reported directly by peer ${escapeHtml(reporterPeer)} · no monitoring server</div>
  `;
  container.classList.remove("is-hidden");
}

export function renderHoverCard(
  card: HTMLElement,
  identity: IdentityId | null,
  secrets: VaultSecret[],
  clientX: number,
  clientY: number,
): void {
  if (identity === null) {
    card.classList.add("is-hidden");
    return;
  }

  const readableCount = secrets.filter((secret) => canIdentityReadSecret(identity, secret)).length;

  let countClass = "badge-locked";
  let countText = "Reads 0 / 8";
  if (readableCount > 0) {
    countClass = "badge-ok";
    countText = `Reads ${readableCount} / ${secrets.length}`;
  }

  let subtitle = `Only unlocks paths under /${identity}/`;
  if (identity === "admin-browser") {
    subtitle = "Encrypts & unlocks all paths locally on laptop";
  } else if (identity === "hogvaults") {
    subtitle = "Stores locked vault 24/7 — cannot read any path";
  }

  const rowsHtml: string[] = [];
  for (const secret of secrets) {
    const readable = canIdentityReadSecret(identity, secret);
    let rowClass = "is-sealed";
    let tagText = "LOCKED";
    if (readable) {
      rowClass = "is-readable";
      tagText = "CAN READ";
    }

    rowsHtml.push(`
      <div class="hover-path-row ${rowClass}">
        <span>${escapeHtml(secret.path)}</span>
        <span class="hover-path-tag">${tagText}</span>
      </div>
    `);
  }

  card.innerHTML = `
    <div class="hover-card-header">
      <span class="hover-card-title">${escapeHtml(getIdentityDisplayName(identity))}</span>
      <span class="hover-card-count ${countClass}">${countText}</span>
    </div>
    <p class="hover-card-sub">${escapeHtml(subtitle)}</p>
    <div class="hover-paths">${rowsHtml.join("")}</div>
  `;

  card.classList.remove("is-hidden");

  const cardWidth = 310;
  const cardHeight = 320;
  let left = clientX + 18;
  let top = clientY - 24;

  if (left + cardWidth > window.innerWidth - 16) {
    left = clientX - cardWidth - 18;
  }

  if (top + cardHeight > window.innerHeight - 16) {
    top = window.innerHeight - cardHeight - 16;
  }

  if (top < 74) {
    top = 74;
  }

  card.style.left = `${left}px`;
  card.style.top = `${top}px`;
}

export function renderStepper(
  container: HTMLElement,
  activeIndex: number,
  onSelect: (index: number) => void,
): void {
  const pillsHtml: string[] = [];
  for (const chapter of CHAPTERS) {
    let activeClass = "";
    if (chapter.index === activeIndex) {
      activeClass = " is-active";
    }

    pillsHtml.push(
      `<button class="stepper-pill${activeClass}" type="button" data-chapter="${chapter.index}">${chapter.index + 1}. ${escapeHtml(chapter.shortTitle)}</button>`,
    );
  }

  container.innerHTML = pillsHtml.join("");

  const buttons = container.querySelectorAll<HTMLButtonElement>("[data-chapter]");
  buttons.forEach((button) => {
    button.addEventListener("click", () => {
      onSelect(Number(button.dataset.chapter));
    });
  });
}

export type LabelRegistry = Map<IdentityId, HTMLElement>;

export function createNodeLabels(layer: HTMLElement, apps: FlyApp[]): LabelRegistry {
  layer.innerHTML = "";
  const registry: LabelRegistry = new Map();

  for (const app of apps) {
    const element = document.createElement("div");
    element.className = "node-label";
    element.innerHTML = `
      <div class="node-label-top">
        <span class="node-label-dot" style="background:${app.accentHex}"></span>
        <span class="node-label-name">${escapeHtml(app.name)}</span>
      </div>
      <div class="node-label-meta" data-meta>${app.machines.length} machines</div>
      <div class="node-label-badge badge-ok" data-badge>Synced</div>
    `;
    layer.appendChild(element);
    registry.set(app.id, element);
  }

  const adminElement = document.createElement("div");
  adminElement.className = "node-label";
  adminElement.innerHTML = `
    <div class="node-label-top">
      <span class="node-label-dot" style="background:${SPECIAL_NODES.adminBrowser.accentHex}"></span>
      <span class="node-label-name">Admin Laptop</span>
    </div>
    <div class="node-label-meta" data-meta>Hogvaults App · Locks locally</div>
    <div class="node-label-badge badge-ok" data-badge>Reads all 8</div>
  `;
  layer.appendChild(adminElement);
  registry.set("admin-browser", adminElement);

  return registry;
}

export function updateNodeLabels(
  registry: LabelRegistry,
  stage: StageHandle,
  diorama: DioramaScene,
  apps: FlyApp[],
  secrets: VaultSecret[],
  adminActive: boolean,
  xrayIdentity: IdentityId | null,
  hogvaultsOffline: boolean,
): void {
  const appById = new Map<AppId, FlyApp>();
  for (const app of apps) {
    appById.set(app.id, app);
  }

  for (const [identity, element] of registry.entries()) {
    if (identity === "admin-browser" && !adminActive) {
      element.style.display = "none";
      continue;
    }

    const worldPos = diorama.labelAnchors.get(identity);
    if (!worldPos) {
      continue;
    }

    const screen = stage.projectToScreen(worldPos);
    if (!screen.visible) {
      element.style.display = "none";
      continue;
    }

    element.style.display = "flex";
    element.style.left = `${screen.x}px`;
    element.style.top = `${screen.y}px`;

    const isFocused = xrayIdentity === identity;
    const isDimmed =
      xrayIdentity !== null &&
      xrayIdentity !== "admin-browser" &&
      xrayIdentity !== "root" &&
      xrayIdentity !== identity;

    element.classList.toggle("is-focused", isFocused);
    element.classList.toggle("is-dimmed", isDimmed);

    if (identity === "admin-browser" || identity === "root") {
      continue;
    }

    const app = appById.get(identity)!;
    if (!app.active) {
      element.style.display = "none";
      continue;
    }

    const badge = element.querySelector<HTMLElement>("[data-badge]")!;
    const meta = element.querySelector<HTMLElement>("[data-meta]")!;
    const dot = element.querySelector<HTMLElement>(".node-label-dot")!;

    const activeMachines = app.machines.filter((machine) => machine.active);
    const readableCount = secrets.filter((secret) => canIdentityReadSecret(app.id, secret)).length;

    if (activeMachines.length === 0) {
      dot.style.background = "#94a3b8";
      meta.textContent = "Replacing machines…";
      badge.className = "node-label-badge badge-warn";
      badge.textContent = "Deploying";
      continue;
    }

    const allOffline = activeMachines.every((machine) => machine.status === "offline");
    const allBooting = activeMachines.every((machine) => machine.status === "booting");
    const version = activeMachines[0].vaultVersion;

    let machineWord = "machines";
    if (activeMachines.length === 1) {
      machineWord = "machine";
    }

    if (allOffline || (app.id === "hogvaults" && hogvaultsOffline)) {
      dot.style.background = "#94a3b8";
      meta.textContent = `${activeMachines.length} ${machineWord}`;
      badge.className = "node-label-badge badge-alert";
      badge.textContent = "Offline";
      continue;
    }

    if (allBooting) {
      dot.style.background = "#94a3b8";
      meta.textContent = `${activeMachines.length} ${machineWord}`;
      badge.className = "node-label-badge badge-warn";
      if (app.id === "hogvaults") {
        badge.textContent = "Fetching locked vault…";
      } else {
        badge.textContent = "Waiting for vault…";
      }

      continue;
    }

    dot.style.background = vaultVersionToHex(version);

    const anyRestarting = activeMachines.some((machine) => machine.status === "restarting");
    const anyVerifying = activeMachines.some((machine) => machine.status === "verifying");
    const anyUnchanged = activeMachines.some((machine) => machine.status === "unchanged");
    const offlineCount = activeMachines.filter((machine) => machine.status === "offline").length;

    meta.textContent = `${activeMachines.length} ${machineWord} · v${version}`;

    if (offlineCount > 0) {
      badge.className = "node-label-badge badge-alert";
      badge.textContent = `${offlineCount} machine dead`;
    } else if (anyRestarting) {
      badge.className = "node-label-badge badge-warn";
      badge.textContent = "Restarting with new key";
    } else if (anyVerifying) {
      badge.className = "node-label-badge badge-warn";
      badge.textContent = "Checking update…";
    } else if (anyUnchanged) {
      badge.className = "node-label-badge badge-ok";
      badge.textContent = "Unchanged · Still running";
    } else if (app.id === "hogvaults") {
      badge.className = "node-label-badge badge-locked";
      badge.textContent = "Stored · Cannot read secrets";
    } else {
      badge.className = "node-label-badge badge-ok";
      badge.textContent = `Reads ${readableCount} secrets`;
    }
  }
}

// support
function escapeHtml(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}
