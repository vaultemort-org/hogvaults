import "./styles.css";
import { CHAPTERS, type ChapterAction } from "./data/chapters";
import { t, type Locale } from "./data/i18n";
import {
  createDynamicApp,
  createInitialApps,
  createInitialSecrets,
  type AppId,
  type FlyApp,
  type IdentityId,
  type MachineStatus,
  type VaultSecret,
} from "./data/topology";
import {
  addAppToDiorama,
  buildDiorama,
  removeAppFromDiorama,
  triggerMachinePulse,
  updateMachineVisuals,
} from "./scene/diorama";
import { vaultVersionToNumber } from "./scene/materials";
import { createPacketSystem, spawnPacket, updatePackets } from "./scene/packets";
import { createStage, type PickResult } from "./scene/stage";
import {
  addNodeLabel,
  createNodeLabels,
  removeNodeLabel,
  renderAppMenu,
  renderCurrentCaption,
  renderHoverCard,
  renderSlackAlert,
  renderStepper,
  updateNodeLabels,
  type AppMenuAction,
  type CaptionButton,
} from "./ui/hud";

const INITIAL_VAULT_VERSION = 42;
const CORE_APP_IDS = new Set<AppId>([
  "hogvaults",
  "ec-mos-jp-gift-app",
  "rnr-uriwake",
  "prosusshop-jp-app",
  "angelux-app",
]);

type PresentationState = {
  locale: Locale;
  chapterIndex: number;
  vaultVersion: number;
  apps: FlyApp[];
  secrets: VaultSecret[];
  adminActive: boolean;
  hoveredIdentity: IdentityId | null;
  menuAppId: AppId | null;
  menuX: number;
  menuY: number;
  alertMachineId: string | null;
  alertAppName: string;
};

const stageContainer = mustGetElement("stage-container");
const labelsLayer = mustGetElement("labels-layer");
const hoverCard = mustGetElement("hover-card");
const appMenu = mustGetElement("app-menu");
const slackToast = mustGetElement("slack-toast");
const focusCaption = mustGetElement("focus-caption");
const stepperPills = mustGetElement("stepper-pills");
const revisionBadge = mustGetElement("vault-revision-badge");
const btnLang = mustGetElement("btn-lang") as HTMLButtonElement;
const btnPrev = mustGetElement("btn-prev") as HTMLButtonElement;
const btnNext = mustGetElement("btn-next") as HTMLButtonElement;

const state: PresentationState = {
  locale: "en",
  chapterIndex: 0,
  vaultVersion: INITIAL_VAULT_VERSION,
  apps: createInitialApps(),
  secrets: createInitialSecrets(),
  adminActive: false,
  hoveredIdentity: null,
  menuAppId: null,
  menuX: 0,
  menuY: 0,
  alertMachineId: null,
  alertAppName: "",
};

const stage = createStage(stageContainer);
const diorama = buildDiorama(state.apps);
const packets = createPacketSystem();
stage.scene.add(diorama.rootGroup);
stage.scene.add(packets.group);

const labelRegistry = createNodeLabels(labelsLayer, state.apps);

let chapterVisitId = 0;
let chapterTimers: number[] = [];
let adminGlowTimer: number | null = null;
let peerHeartbeatTimer = 0;
let dynamicAppCounter = 0;

stage.attachPointer(diorama.pickables, handleHover, handleClick);

btnPrev.addEventListener("click", () => {
  goToChapter((state.chapterIndex - 1 + CHAPTERS.length) % CHAPTERS.length);
});

btnNext.addEventListener("click", () => {
  goToChapter((state.chapterIndex + 1) % CHAPTERS.length);
});

btnLang.addEventListener("click", () => {
  if (state.locale === "en") {
    state.locale = "ja";
  } else {
    state.locale = "en";
  }

  document.documentElement.lang = state.locale;
  applyLocaleToUi();
});

window.addEventListener("keydown", (event) => {
  if (event.key === "ArrowRight") {
    goToChapter((state.chapterIndex + 1) % CHAPTERS.length);
  } else if (event.key === "ArrowLeft") {
    goToChapter((state.chapterIndex - 1 + CHAPTERS.length) % CHAPTERS.length);
  } else if (event.key === "Escape") {
    closeAppMenu();
  }
});

window.addEventListener("resize", () => {
  stage.resize();
});

applyLocaleToUi();
goToChapter(0);

let lastTime = performance.now();

function animate(now: number): void {
  requestAnimationFrame(animate);
  const dt = Math.min(0.05, (now - lastTime) / 1000);
  lastTime = now;
  const elapsed = now / 1000;

  peerHeartbeatTimer += dt;
  if (peerHeartbeatTimer > 1.65) {
    peerHeartbeatTimer = 0;
    spawnPeerHeartbeat();
  }

  stage.updateCameraTransition(dt);
  updateMachineVisuals(
    diorama,
    state.apps,
    state.adminActive,
    state.hoveredIdentity,
    false,
    dt,
    elapsed,
  );
  updatePackets(packets, dt);
  stage.renderer.render(stage.scene, stage.camera);

  updateNodeLabels(
    labelRegistry,
    stage,
    diorama,
    state.apps,
    state.secrets,
    state.adminActive,
    state.hoveredIdentity,
    false,
    state.locale,
  );
}

requestAnimationFrame(animate);

// support
function applyLocaleToUi(): void {
  const strings = t(state.locale);
  btnLang.textContent = strings.langSwitch;

  renderChapterCaption();
  renderStepper(stepperPills, state.chapterIndex, state.locale, goToChapter);
  updateRevisionBadge();
  renderSlackAlert(slackToast, state.alertMachineId, state.alertAppName, state.locale);

  if (state.menuAppId !== null) {
    renderAppMenu(appMenu, state.menuAppId, state.locale, state.menuX, state.menuY, handleAppMenuAction);
  }
}

function clearChapterTimers(): void {
  for (const timer of chapterTimers) {
    window.clearTimeout(timer);
  }

  chapterTimers = [];
}

function scheduleChapterTimer(delayMs: number, task: () => void): void {
  const visitId = chapterVisitId;
  const timer = window.setTimeout(() => {
    if (chapterVisitId === visitId) {
      task();
    }
  }, delayMs);
  chapterTimers.push(timer);
}

function goToChapter(index: number): void {
  chapterVisitId += 1;
  clearChapterTimers();

  state.chapterIndex = index;
  const chapter = CHAPTERS[index];

  stage.setCameraGoal(chapter.cameraPosition, chapter.cameraTarget);
  state.hoveredIdentity = null;
  state.alertMachineId = null;
  state.alertAppName = "";
  closeAppMenu();
  renderHoverCard(hoverCard, null, state.secrets, state.locale, 0, 0);
  renderSlackAlert(slackToast, null, "", state.locale);

  applyChapterTopology(index);

  renderChapterCaption();
  renderStepper(stepperPills, index, state.locale, goToChapter);
  updateRevisionBadge();
}

function setAppMachinesStatus(app: FlyApp, status: MachineStatus, active = true): void {
  for (const machine of app.machines) {
    machine.active = active;
    machine.status = status;
    machine.vaultVersion = state.vaultVersion;
  }
}

function applyChapterTopology(index: number): void {
  if (index !== 9) {
    cleanupDynamicApps();
  }

  const hogvaults = findAppById("hogvaults");
  const mos = findAppById("ec-mos-jp-gift-app");
  const mosThird = mos.machines.find((machine) => machine.id === "ec-mos-nrt-c")!;
  const rnr = findAppById("rnr-uriwake");
  const prosus = findAppById("prosusshop-jp-app");
  const angelux = findAppById("angelux-app");

  for (const app of state.apps) {
    setAppMachinesStatus(app, "running", true);
  }

  if (index === 0) {
    state.adminActive = false;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = false;
    rnr.active = false;
    prosus.active = false;
    angelux.active = false;
    return;
  }

  if (index === 1) {
    state.adminActive = false;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = false;
    rnr.active = false;
    prosus.active = false;
    angelux.active = false;

    scheduleChapterTimer(600, () => {
      addMosThirdMachine();
    });
    return;
  }

  if (index === 2) {
    state.adminActive = false;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = true;
    rnr.active = false;
    prosus.active = false;
    angelux.active = false;

    scheduleChapterTimer(450, () => {
      joinAppToMesh("rnr-uriwake", "ec-mos-jp-gift-app");
    });
    scheduleChapterTimer(1750, () => {
      joinAppToMesh("prosusshop-jp-app", "rnr-uriwake");
    });
    scheduleChapterTimer(3050, () => {
      joinAppToMesh("angelux-app", "ec-mos-jp-gift-app");
    });
    return;
  }

  if (index === 3) {
    state.adminActive = true;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = true;
    rnr.active = true;
    prosus.active = true;
    angelux.active = true;

    scheduleChapterTimer(750, () => {
      triggerSecretRotation("ec-mos-jp-gift-app");
    });
    return;
  }

  if (index === 4) {
    state.adminActive = true;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = true;
    rnr.active = true;
    prosus.active = true;
    angelux.active = true;

    scheduleChapterTimer(750, () => {
      state.adminActive = false;
      spawnPeerHeartbeat();
      renderChapterCaption();
    });
    return;
  }

  if (index === 5) {
    state.adminActive = false;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = true;
    rnr.active = true;
    prosus.active = true;
    angelux.active = true;

    scheduleChapterTimer(650, () => {
      runDeploymentDemo("ec-mos-jp-gift-app");
    });
    return;
  }

  if (index === 6) {
    state.adminActive = false;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = true;
    rnr.active = true;
    prosus.active = true;
    angelux.active = true;

    scheduleChapterTimer(550, () => {
      runStaggeredOutage();
    });
    return;
  }

  if (index === 7) {
    state.adminActive = false;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = true;
    rnr.active = true;
    prosus.active = true;
    angelux.active = true;

    scheduleChapterTimer(500, () => {
      runBackupCycle();
    });
    return;
  }

  if (index === 8) {
    state.adminActive = false;
    hogvaults.active = false;
    mos.active = true;
    mosThird.active = true;
    rnr.active = true;
    prosus.active = true;
    angelux.active = true;

    scheduleChapterTimer(600, () => {
      runMachineAlertDemo("rnr-uriwake");
    });
    return;
  }

  // Step 10: Interactive Playground starts with 3 apps online so you can add more, click any app, or change via laptop
  state.adminActive = true;
  hogvaults.active = false;
  mos.active = true;
  mosThird.active = true;
  rnr.active = true;
  prosus.active = true;
  angelux.active = false;
}

function runMachineAlertDemo(targetAppId: AppId): void {
  const visitId = chapterVisitId;
  state.alertMachineId = null;
  state.alertAppName = "";
  renderSlackAlert(slackToast, null, "", state.locale);

  const targetApp = findAppById(targetAppId);
  const failingMachine = targetApp.machines[targetApp.machines.length - 1];
  setAppMachinesStatus(targetApp, "running", true);
  updateRevisionBadge();

  scheduleChapterTimer(350, () => {
    failingMachine.status = "offline";
    triggerMachinePulse(diorama, failingMachine.id, 0xdc2626);
    updateRevisionBadge();
  });

  scheduleChapterTimer(1000, () => {
    const reporters = findOnlinePeersExcluding(targetAppId).slice(0, 2);
    if (reporters.length === 0) {
      return;
    }

    reporters.forEach((peerId, idx) => {
      spawnPacket(packets, diorama, peerId, targetAppId, {
        colorHex: 0xd97706,
        speed: 0.9 - idx * 0.05,
        onArrive: () => {
          if (chapterVisitId !== visitId) {
            return;
          }

          triggerMachinePulse(diorama, failingMachine.id, 0xdc2626);
          const peerApp = findAppById(peerId);
          for (const machine of peerApp.machines) {
            if (machine.active) {
              triggerMachinePulse(diorama, machine.id, 0xd97706);
            }
          }

          if (idx === 0) {
            state.alertMachineId = failingMachine.id;
            state.alertAppName = targetAppId;
            renderSlackAlert(slackToast, state.alertMachineId, state.alertAppName, state.locale);
          }
        },
      });
    });
  });
}

function addMosThirdMachine(): void {
  const mos = findAppById("ec-mos-jp-gift-app");
  const mosThird = mos.machines.find((machine) => machine.id === "ec-mos-nrt-c")!;

  mosThird.active = true;
  mosThird.status = "running";
  mosThird.vaultVersion = state.vaultVersion;
  updateRevisionBadge();

  triggerMachinePulse(diorama, mosThird.id, vaultVersionToNumber(state.vaultVersion));
}

function runDeploymentDemo(targetAppId: AppId): void {
  const targetApp = findAppById(targetAppId);

  setAppMachinesStatus(targetApp, "offline", false);
  updateRevisionBadge();

  scheduleChapterTimer(850, () => {
    setAppMachinesStatus(targetApp, "booting", true);
    updateRevisionBadge();
  });

  scheduleChapterTimer(1750, () => {
    const peers = findOnlinePeersExcluding(targetAppId);
    const seedPeer: IdentityId = peers[0] ?? "admin-browser";
    const versionColorHex = vaultVersionToNumber(state.vaultVersion);

    spawnPacket(packets, diorama, seedPeer, targetAppId, {
      colorHex: versionColorHex,
      speed: 0.9,
      onArrive: () => {
        setAppMachinesStatus(targetApp, "running", true);
        updateRevisionBadge();
        for (const machine of targetApp.machines) {
          triggerMachinePulse(diorama, machine.id, versionColorHex);
        }
      },
    });
  });
}

function runStaggeredOutage(): void {
  clearChapterTimers();

  const outageOrder: Array<Exclude<AppId, "hogvaults">> = [
    "angelux-app",
    "prosusshop-jp-app",
    "rnr-uriwake",
    "ec-mos-jp-gift-app",
  ];

  for (const appId of outageOrder) {
    setAppMachinesStatus(findAppById(appId), "running", true);
  }

  updateRevisionBadge();

  outageOrder.forEach((appId, step) => {
    scheduleChapterTimer(step * 700, () => {
      const app = findAppById(appId);
      setAppMachinesStatus(app, "offline", true);
      updateRevisionBadge();
    });
  });
}

function runBackupCycle(): void {
  const hogvaults = findAppById("hogvaults");
  const versionColorHex = vaultVersionToNumber(state.vaultVersion);

  hogvaults.active = true;
  setAppMachinesStatus(hogvaults, "booting", true);
  updateRevisionBadge();

  scheduleChapterTimer(950, () => {
    spawnPacket(packets, diorama, "ec-mos-jp-gift-app", "hogvaults", {
      colorHex: versionColorHex,
      speed: 0.9,
      onArrive: () => {
        if (state.chapterIndex !== 7) {
          return;
        }

        setAppMachinesStatus(hogvaults, "running", true);
        updateRevisionBadge();
        for (const machine of hogvaults.machines) {
          triggerMachinePulse(diorama, machine.id, versionColorHex);
        }
      },
    });
  });

  scheduleChapterTimer(3500, () => {
    hogvaults.active = false;
    updateRevisionBadge();
  });

  scheduleChapterTimer(5600, () => {
    runBackupCycle();
  });
}

function joinAppToMesh(appId: AppId, seedPeer: IdentityId): void {
  const visitId = chapterVisitId;
  const app = findAppById(appId);
  app.active = true;
  setAppMachinesStatus(app, "booting", true);
  updateRevisionBadge();
  renderChapterCaption();

  const versionColorHex = vaultVersionToNumber(state.vaultVersion);
  scheduleChapterTimer(650, () => {
    spawnPacket(packets, diorama, seedPeer, appId, {
      colorHex: versionColorHex,
      speed: 0.9,
      onArrive: () => {
        if (chapterVisitId !== visitId) {
          return;
        }

        setAppMachinesStatus(app, "running", true);
        updateRevisionBadge();
        for (const machine of app.machines) {
          triggerMachinePulse(diorama, machine.id, versionColorHex);
        }
      },
    });
  });
}

function addRandomApp(): void {
  const inactiveCore = state.apps.filter((app) => !app.active);
  if (inactiveCore.length > 0) {
    const chosen = inactiveCore[Math.floor(Math.random() * inactiveCore.length)];
    const peers = findOnlinePeersExcluding(chosen.id);
    const seedPeer: IdentityId = peers[0] ?? "admin-browser";
    joinAppToMesh(chosen.id, seedPeer);
    return;
  }

  const created = createDynamicApp(dynamicAppCounter, state.vaultVersion);
  dynamicAppCounter += 1;

  state.apps.push(created.app);
  state.secrets.push(...created.secrets);
  addAppToDiorama(diorama, created.app);
  addNodeLabel(labelsLayer, labelRegistry, created.app);

  const peers = findOnlinePeersExcluding(created.app.id);
  const seedPeer: IdentityId = peers[0] ?? "admin-browser";
  joinAppToMesh(created.app.id, seedPeer);
}

function cleanupDynamicApps(): void {
  for (let index = state.apps.length - 1; index >= 0; index -= 1) {
    const app = state.apps[index];
    if (CORE_APP_IDS.has(app.id)) {
      continue;
    }

    removeAppFromDiorama(diorama, app.id);
    removeNodeLabel(labelRegistry, app.id);
    state.apps.splice(index, 1);
  }

  for (let index = state.secrets.length - 1; index >= 0; index -= 1) {
    if (!CORE_APP_IDS.has(state.secrets[index].appId)) {
      state.secrets.splice(index, 1);
    }
  }
}

function changeRandomAppViaLaptop(): void {
  const candidates = state.apps.filter(
    (app) => app.active && app.id !== "hogvaults" && app.machines.some((m) => m.status !== "offline"),
  );
  if (candidates.length === 0) {
    return;
  }

  const chosen = candidates[Math.floor(Math.random() * candidates.length)];
  triggerSecretRotation(chosen.id as Exclude<AppId, "hogvaults">);
}

function toggleAdminLaptop(): void {
  state.adminActive = !state.adminActive;
  if (!state.adminActive) {
    spawnPeerHeartbeat();
  }

  renderChapterCaption();
}

function buildCaptionButtons(actions: ChapterAction[]): CaptionButton[] {
  const strings = t(state.locale);
  const buttons: CaptionButton[] = [];

  for (let index = 0; index < actions.length; index += 1) {
    const action = actions[index];

    if (action.id === "rotate-target") {
      buttons.push({ label: strings.actionUpdateRnr });
    } else if (action.id === "toggle-laptop") {
      if (state.adminActive) {
        buttons.push({ label: strings.actionCloseLaptop });
      } else {
        buttons.push({ label: strings.actionOpenLaptop });
      }
    } else if (action.id === "replay-deploy") {
      buttons.push({ label: strings.actionReplayDeploy });
    } else if (action.id === "replay-outage") {
      buttons.push({ label: strings.actionReplayOutage });
    } else if (action.id === "replay-alert") {
      buttons.push({ label: strings.actionReplayAlert });
    } else if (action.id === "playground-change") {
      if (state.adminActive) {
        buttons.push({ label: strings.actionPlaygroundChange });
      } else {
        buttons.push({ label: strings.actionConnectLaptop });
      }
    } else if (action.id === "playground-add-app") {
      buttons.push({ label: strings.actionPlaygroundAddApp, secondary: true });
    }
  }

  return buttons;
}

function renderChapterCaption(): void {
  const chapter = CHAPTERS[state.chapterIndex];
  const buttons = buildCaptionButtons(chapter.actions);

  renderCurrentCaption(focusCaption, state.chapterIndex, state.locale, buttons, (actionIndex) => {
    const action = chapter.actions[actionIndex];
    if (action) {
      handleChapterAction(action);
    }
  });
}

function handleChapterAction(action: ChapterAction): void {
  if (action.id === "toggle-laptop") {
    toggleAdminLaptop();
    return;
  }

  if (action.id === "rotate-target") {
    triggerSecretRotation(action.targetApp);
    return;
  }

  if (action.id === "replay-deploy") {
    runDeploymentDemo("ec-mos-jp-gift-app");
    return;
  }

  if (action.id === "replay-outage") {
    runStaggeredOutage();
    return;
  }

  if (action.id === "replay-alert") {
    runMachineAlertDemo("rnr-uriwake");
    return;
  }

  if (action.id === "playground-change") {
    if (!state.adminActive) {
      state.adminActive = true;
      renderChapterCaption();
      return;
    }

    changeRandomAppViaLaptop();
    return;
  }

  if (action.id === "playground-add-app") {
    addRandomApp();
  }
}

function handleHover(pick: PickResult | null, clientX: number, clientY: number): void {
  if (state.menuAppId !== null) {
    renderHoverCard(hoverCard, null, state.secrets, state.locale, 0, 0);
    return;
  }

  let nextIdentity: IdentityId | null = null;
  if (pick) {
    if (pick.kind === "machine" || pick.kind === "app") {
      const app = findAppById(pick.appId);
      if (app.active) {
        nextIdentity = pick.appId;
      }
    } else if (pick.identity === "admin-browser" && state.adminActive) {
      nextIdentity = "admin-browser";
    }
  }

  state.hoveredIdentity = nextIdentity;
  renderHoverCard(hoverCard, nextIdentity, state.secrets, state.locale, clientX, clientY);
}

function handleClick(pick: PickResult | null, clientX: number, clientY: number): void {
  if (state.chapterIndex !== 9) {
    return;
  }

  if (!pick) {
    closeAppMenu();
    return;
  }

  let menuTarget: IdentityId | null = null;
  if (pick.kind === "special") {
    if (pick.identity === "admin-browser" && state.adminActive) {
      menuTarget = "admin-browser";
    }
  } else {
    const app = findAppById(pick.appId);
    if (app.active) {
      menuTarget = pick.appId;
    }
  }

  if (menuTarget === null) {
    closeAppMenu();
    return;
  }

  state.menuAppId = menuTarget;
  state.menuX = clientX;
  state.menuY = clientY;
  state.hoveredIdentity = null;
  renderHoverCard(hoverCard, null, state.secrets, state.locale, 0, 0);
  renderAppMenu(appMenu, menuTarget, state.locale, clientX, clientY, handleAppMenuAction);
}

function handleAppMenuAction(action: AppMenuAction): void {
  const targetIdentity = state.menuAppId;
  closeAppMenu();
  if (targetIdentity === null) {
    return;
  }

  if (action === "disconnect-laptop") {
    state.adminActive = false;
    renderChapterCaption();
    return;
  }

  if (action === "redeploy") {
    runDeploymentDemo(targetIdentity);
    return;
  }

  if (action === "kill-alert") {
    runMachineAlertDemo(targetIdentity);
    return;
  }

  const app = findAppById(targetIdentity);
  if (CORE_APP_IDS.has(targetIdentity)) {
    app.active = false;
  } else {
    removeAppFromDiorama(diorama, targetIdentity);
    removeNodeLabel(labelRegistry, targetIdentity);
    const appIndex = state.apps.findIndex((entry) => entry.id === targetIdentity);
    if (appIndex >= 0) {
      state.apps.splice(appIndex, 1);
    }
    for (let index = state.secrets.length - 1; index >= 0; index -= 1) {
      if (state.secrets[index].appId === targetIdentity) {
        state.secrets.splice(index, 1);
      }
    }
  }

  updateRevisionBadge();
  renderChapterCaption();
}

function closeAppMenu(): void {
  state.menuAppId = null;
  renderAppMenu(appMenu, null, state.locale, 0, 0, handleAppMenuAction);
}

function triggerSecretRotation(targetAppId: Exclude<AppId, "hogvaults">): void {
  const targetApp = findAppById(targetAppId);
  if (!targetApp.active) {
    return;
  }

  state.adminActive = true;
  const secret = state.secrets.find((entry) => entry.appId === targetAppId)!;

  state.vaultVersion += 1;
  const nextVersion = state.vaultVersion;
  secret.isRotated = true;
  updateRevisionBadge();

  const versionColorHex = vaultVersionToNumber(nextVersion);

  if (adminGlowTimer !== null) {
    window.clearTimeout(adminGlowTimer);
  }

  diorama.adminScreenMaterial.emissive.setHex(versionColorHex);
  diorama.adminScreenMaterial.emissiveIntensity = 0.55;
  adminGlowTimer = window.setTimeout(() => {
    diorama.adminScreenMaterial.emissiveIntensity = 0.08;
    adminGlowTimer = null;
  }, 650);

  const delivered = new Set<AppId>();

  const deliverToApp = (appId: AppId, fromPeer: IdentityId) => {
    const app = findAppById(appId);
    if (!app.active || delivered.has(appId)) {
      return;
    }

    delivered.add(appId);

    spawnPacket(packets, diorama, fromPeer, appId, {
      colorHex: versionColorHex,
      speed: 0.9,
      onArrive: () => {
        applyRevisionToApp(appId, targetAppId, nextVersion, versionColorHex);

        for (const neighbor of findOnlinePeersExcluding(appId)) {
          deliverToApp(neighbor, appId);
        }
      },
    });
  };

  const onlinePeers = findOnlinePeersExcluding(null);
  const firstTarget = onlinePeers[0] ?? targetAppId;
  deliverToApp(firstTarget, "admin-browser");
}

function applyRevisionToApp(
  appId: AppId,
  changedAppId: Exclude<AppId, "hogvaults">,
  version: number,
  colorHex: number,
): void {
  const app = findAppById(appId);

  for (const machine of app.machines) {
    if (!machine.active || machine.status === "offline") {
      continue;
    }

    machine.status = "verifying";
    machine.vaultVersion = version;
    triggerMachinePulse(diorama, machine.id, 0xd97706);
  }

  window.setTimeout(() => {
    for (const machine of app.machines) {
      if (!machine.active || machine.vaultVersion !== version || machine.status === "offline") {
        continue;
      }

      if (app.id === changedAppId) {
        machine.status = "restarting";
        machine.restartCount += 1;
        triggerMachinePulse(diorama, machine.id, 0xd94826);
      } else {
        machine.status = "unchanged";
        triggerMachinePulse(diorama, machine.id, colorHex);
      }
    }
  }, 800);

  window.setTimeout(() => {
    for (const machine of app.machines) {
      if (machine.active && machine.vaultVersion === version && machine.status === "restarting") {
        machine.status = "running";
        triggerMachinePulse(diorama, machine.id, 0x16a34a);
      }
    }
  }, 5400);
}

function spawnPeerHeartbeat(): void {
  const onlineApps = findOnlinePeersExcluding(null);
  if (onlineApps.length < 2) {
    return;
  }

  const fromIndex = Math.floor(Math.random() * onlineApps.length);
  let toIndex = Math.floor(Math.random() * (onlineApps.length - 1));
  if (toIndex >= fromIndex) {
    toIndex += 1;
  }

  spawnPacket(packets, diorama, onlineApps[fromIndex], onlineApps[toIndex], {
    colorHex: vaultVersionToNumber(state.vaultVersion),
    speed: 0.72,
  });
}

function findOnlinePeersExcluding(excluded: AppId | null): AppId[] {
  const result: AppId[] = [];
  for (const app of state.apps) {
    if (!app.active || app.id === excluded) {
      continue;
    }

    const hasOnline = app.machines.some(
      (machine) => machine.active && machine.status !== "offline" && machine.status !== "booting",
    );
    if (hasOnline) {
      result.push(app.id);
    }
  }

  return result;
}

function updateRevisionBadge(): void {
  let onlineApps = 0;
  let onlineMachines = 0;

  for (const app of state.apps) {
    if (!app.active) {
      continue;
    }

    const activeOnline = app.machines.filter(
      (machine) => machine.active && machine.status !== "offline",
    );
    if (activeOnline.length > 0) {
      onlineApps += 1;
      onlineMachines += activeOnline.length;
    }
  }

  revisionBadge.textContent = t(state.locale).topbarStats(
    state.vaultVersion,
    onlineApps,
    onlineMachines,
  );
}

function findAppById(appId: AppId): FlyApp {
  return state.apps.find((app) => app.id === appId)!;
}

function mustGetElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!element) {
    throw new Error(`Missing required element #${id}`);
  }

  return element;
}
