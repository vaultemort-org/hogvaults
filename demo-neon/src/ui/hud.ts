import { CHAPTERS } from "../data/chapters";
import { getLocalizedIdentityName, t, type Locale } from "../data/i18n";
import {
  SPECIAL_NODES,
  canIdentityReadSecret,
  type AppId,
  type FlyApp,
  type IdentityId,
  type VaultSecret,
} from "../data/topology";
import type { DioramaScene } from "../scene/diorama";
import { vaultVersionToHex } from "../scene/materials";
import type { StageHandle } from "../scene/stage";

export type CaptionButton = {
  label: string;
  disabled?: boolean;
  secondary?: boolean;
};

export function renderCurrentCaption(
  container: HTMLElement,
  activeIndex: number,
  locale: Locale,
  buttons: CaptionButton[],
  onAction: (actionIndex: number) => void,
): void {
  const chapter = CHAPTERS[activeIndex];
  const copy = t(locale).chapters[activeIndex];

  let buttonsHtml = "";
  if (buttons.length > 0) {
    const items: string[] = [];
    for (let index = 0; index < buttons.length; index += 1) {
      const button = buttons[index];
      let extraClass = "";
      if (button.secondary) {
        extraClass = " is-secondary";
      }

      let disabledAttr = "";
      if (button.disabled) {
        disabledAttr = " disabled";
      }

      items.push(
        `<button class="action-btn${extraClass}" type="button" data-focus-action="${index}"${disabledAttr}>${escapeHtml(button.label)}</button>`,
      );
    }

    buttonsHtml = `<div class="focus-actions">${items.join("")}</div>`;
  }

  container.innerHTML = `
    <div class="story-line">
      <span class="story-num">${escapeHtml(chapter.tag)}</span>
      <span>${escapeHtml(copy.comment)}</span>
    </div>
    ${buttonsHtml}
  `;

  container.querySelectorAll<HTMLButtonElement>("[data-focus-action]").forEach((button) => {
    button.addEventListener("click", () => {
      onAction(Number(button.dataset.focusAction));
    });
  });
}

export type AppMenuAction = "redeploy" | "kill-alert" | "remove" | "disconnect-laptop";

export function renderAppMenu(
  menu: HTMLElement,
  identity: IdentityId | null,
  locale: Locale,
  clientX: number,
  clientY: number,
  onSelect: (action: AppMenuAction) => void,
): void {
  if (identity === null) {
    menu.classList.add("is-hidden");
    return;
  }

  const strings = t(locale);
  if (identity === "admin-browser") {
    menu.innerHTML = `
      <div class="app-menu-title">${escapeHtml(strings.adminLaptopName)}</div>
      <button class="app-menu-item is-danger" type="button" data-menu-action="disconnect-laptop">${escapeHtml(strings.menuDisconnectLaptop)}</button>
    `;
  } else {
    menu.innerHTML = `
      <div class="app-menu-title">${escapeHtml(identity)}</div>
      <button class="app-menu-item" type="button" data-menu-action="redeploy">${escapeHtml(strings.menuRedeploy)}</button>
      <button class="app-menu-item" type="button" data-menu-action="kill-alert">${escapeHtml(strings.menuKillAlert)}</button>
      <button class="app-menu-item is-danger" type="button" data-menu-action="remove">${escapeHtml(strings.menuRemoveApp)}</button>
    `;
  }

  menu.classList.remove("is-hidden");

  const menuWidth = 220;
  const menuHeight = 155;
  let left = clientX + 10;
  let top = clientY + 10;

  if (left + menuWidth > window.innerWidth - 16) {
    left = clientX - menuWidth - 10;
  }

  if (top + menuHeight > window.innerHeight - 16) {
    top = window.innerHeight - menuHeight - 16;
  }

  if (top < 74) {
    top = 74;
  }

  menu.style.left = `${left}px`;
  menu.style.top = `${top}px`;

  menu.querySelectorAll<HTMLButtonElement>("[data-menu-action]").forEach((button) => {
    button.addEventListener("click", () => {
      onSelect(button.dataset.menuAction as AppMenuAction);
    });
  });
}

export function renderSlackAlert(
  container: HTMLElement,
  machineId: string | null,
  appName: string,
  locale: Locale,
): void {
  if (machineId === null) {
    container.classList.add("is-hidden");
    return;
  }

  const strings = t(locale);

  container.innerHTML = `
    <div class="slack-attachment">
      <div class="slack-title">${escapeHtml(strings.slackTitle)}</div>
      <div class="slack-body">${escapeHtml(strings.slackBody)}</div>
      <pre class="slack-code">app: ${escapeHtml(appName)}
machine id: 86765ebe63e448
service: app</pre>
    </div>
  `;
  container.classList.remove("is-hidden");
}

export function renderHoverCard(
  card: HTMLElement,
  identity: IdentityId | null,
  secrets: VaultSecret[],
  locale: Locale,
  clientX: number,
  clientY: number,
): void {
  if (identity === null) {
    card.classList.add("is-hidden");
    return;
  }

  const strings = t(locale);
  const readableCount = secrets.filter((secret) => canIdentityReadSecret(identity, secret)).length;

  let countClass = "badge-locked";
  let countText = strings.readsZero;
  if (readableCount > 0) {
    countClass = "badge-ok";
    countText = strings.readsCount(readableCount, secrets.length);
  }

  let subtitle = strings.hoverAppSub(identity);
  if (identity === "admin-browser") {
    subtitle = strings.hoverAdminSub;
  } else if (identity === "hogvaults") {
    subtitle = strings.hoverBackupSub;
  }

  const rowsHtml: string[] = [];
  for (const secret of secrets) {
    const readable = canIdentityReadSecret(identity, secret);
    let rowClass = "is-sealed";
    let tagText = strings.locked;
    if (readable) {
      rowClass = "is-readable";
      tagText = strings.canRead;
    }

    rowsHtml.push(`
      <div class="hover-path-row ${rowClass}">
        <span>${escapeHtml(secret.path)}</span>
        <span class="hover-path-tag">${escapeHtml(tagText)}</span>
      </div>
    `);
  }

  card.innerHTML = `
    <div class="hover-card-header">
      <span class="hover-card-title">${escapeHtml(getLocalizedIdentityName(identity, locale))}</span>
      <span class="hover-card-count ${countClass}">${escapeHtml(countText)}</span>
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
  locale: Locale,
  onSelect: (index: number) => void,
): void {
  const chaptersCopy = t(locale).chapters;
  const pillsHtml: string[] = [];
  for (const chapter of CHAPTERS) {
    let activeClass = "";
    if (chapter.index === activeIndex) {
      activeClass = " is-active";
    }

    const title = chaptersCopy[chapter.index].shortTitle;
    pillsHtml.push(
      `<button class="stepper-pill${activeClass}" type="button" data-chapter="${chapter.index}">${chapter.index + 1}. ${escapeHtml(title)}</button>`,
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

export function addNodeLabel(layer: HTMLElement, registry: LabelRegistry, app: FlyApp): void {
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

export function removeNodeLabel(registry: LabelRegistry, appId: AppId): void {
  const element = registry.get(appId);
  if (element) {
    element.remove();
    registry.delete(appId);
  }
}

export function createNodeLabels(layer: HTMLElement, apps: FlyApp[]): LabelRegistry {
  layer.innerHTML = "";
  const registry: LabelRegistry = new Map();

  for (const app of apps) {
    addNodeLabel(layer, registry, app);
  }

  const adminElement = document.createElement("div");
  adminElement.className = "node-label";
  adminElement.innerHTML = `
    <div class="node-label-top">
      <span class="node-label-dot" style="background:${SPECIAL_NODES.adminBrowser.accentHex}"></span>
      <span class="node-label-name" data-admin-name>Admin Laptop</span>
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
  locale: Locale,
): void {
  const strings = t(locale);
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

    if (identity === "admin-browser") {
      element.querySelector<HTMLElement>("[data-admin-name]")!.textContent = strings.adminLaptopName;
      element.querySelector<HTMLElement>("[data-meta]")!.textContent = strings.adminLaptopMeta;
      element.querySelector<HTMLElement>("[data-badge]")!.textContent = strings.adminLaptopBadge;
      continue;
    }

    if (identity === "root") {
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
      meta.textContent = strings.replacingMachines;
      badge.className = "node-label-badge badge-warn";
      badge.textContent = strings.deploying;
      continue;
    }

    const allOffline = activeMachines.every((machine) => machine.status === "offline");
    const allBooting = activeMachines.every((machine) => machine.status === "booting");
    const version = activeMachines[0].vaultVersion;
    const countText = strings.machineCount(activeMachines.length);

    if (allOffline || (app.id === "hogvaults" && hogvaultsOffline)) {
      dot.style.background = "#94a3b8";
      meta.textContent = countText;
      badge.className = "node-label-badge badge-alert";
      badge.textContent = strings.offline;
      continue;
    }

    if (allBooting) {
      dot.style.background = "#94a3b8";
      meta.textContent = countText;
      badge.className = "node-label-badge badge-warn";
      if (app.id === "hogvaults") {
        badge.textContent = strings.fetchingVault;
      } else {
        badge.textContent = strings.waitingVault;
      }

      continue;
    }

    dot.style.background = vaultVersionToHex(version);

    const anyRestarting = activeMachines.some((machine) => machine.status === "restarting");
    const anyVerifying = activeMachines.some((machine) => machine.status === "verifying");
    const anyUnchanged = activeMachines.some((machine) => machine.status === "unchanged");
    const offlineCount = activeMachines.filter((machine) => machine.status === "offline").length;

    meta.textContent = `${countText} · v${version}`;

    if (offlineCount > 0) {
      badge.className = "node-label-badge badge-alert";
      badge.textContent = strings.machineDead(offlineCount);
    } else if (anyRestarting) {
      badge.className = "node-label-badge badge-warn";
      badge.textContent = strings.restartingKey;
    } else if (anyVerifying) {
      badge.className = "node-label-badge badge-warn";
      badge.textContent = strings.checkingUpdate;
    } else if (anyUnchanged) {
      badge.className = "node-label-badge badge-ok";
      badge.textContent = strings.unchangedRunning;
    } else if (app.id === "hogvaults") {
      badge.className = "node-label-badge badge-locked";
      badge.textContent = strings.storedCannotRead;
    } else {
      badge.className = "node-label-badge badge-ok";
      badge.textContent = strings.readsSecrets(readableCount);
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
