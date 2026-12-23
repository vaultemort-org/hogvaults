import "./styles.css";
import { CHAPTERS, type ChapterAction } from "./data/chapters";
import { t, type Locale } from "./data/i18n";
import {
  createInitialApps,
  createInitialSecrets,
  type AppId,
  type FlyApp,
  type IdentityId,
  type MachineStatus,
  type VaultSecret,
} from "./data/topology";
import { buildDiorama, triggerMachinePulse, updateMachineVisuals } from "./scene/diorama";
import { vaultVersionToNumber } from "./scene/materials";
import { createPacketSystem, spawnPacket, updatePackets } from "./scene/packets";
import { createStage, type PickResult } from "./scene/stage";
import {
  createNodeLabels,
  renderCurrentCaption,
  renderHoverCard,
  renderSlackAlert,
  renderStepper,
  updateNodeLabels,
} from "./ui/hud";

const INITIAL_VAULT_VERSION = 42;

const GOSSIP_NEIGHBORS: Record<AppId, AppId[]> = {
  hogvaults: ["ec-mos-jp-gift-app", "angelux-app", "prosusshop-jp-app"],
  "ec-mos-jp-gift-app": ["rnr-uriwake", "angelux-app", "hogvaults"],
  "rnr-uriwake": ["prosusshop-jp-app", "angelux-app"],
  "prosusshop-jp-app": ["angelux-app", "rnr-uriwake"],
  "angelux-app": ["prosusshop-jp-app", "rnr-uriwake"],
};

type PresentationState = {
  locale: Locale;
  chapterIndex: number;
  vaultVersion: number;
  apps: FlyApp[];
  secrets: VaultSecret[];
  adminActive: boolean;
  hoveredIdentity: IdentityId | null;
  alertMachineId: string | null;
  alertReporter: string;
  autoplay: boolean;
};

const stageContainer = mustGetElement("stage-container");
const labelsLayer = mustGetElement("labels-layer");
const hoverCard = mustGetElement("hover-card");
const slackToast = mustGetElement("slack-toast");
const focusCaption = mustGetElement("focus-caption");
const stepperPills = mustGetElement("stepper-pills");
const revisionBadge = mustGetElement("vault-revision-badge");
const hoverHint = mustGetElement("hover-hint");
const autoplayLabel = mustGetElement("autoplay-label");
const btnLang = mustGetElement("btn-lang") as HTMLButtonElement;
const btnAutoplay = mustGetElement("btn-autoplay") as HTMLButtonElement;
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
  alertMachineId: null,
  alertReporter: "",
  autoplay: false,
};

const stage = createStage(stageContainer);
const diorama = buildDiorama(state.apps);
const packets = createPacketSystem();
stage.scene.add(diorama.rootGroup);
stage.scene.add(packets.group);

const labelRegistry = createNodeLabels(labelsLayer, state.apps);

let chapterVisitId = 0;
let chapterTimers: number[] = [];
let autoplayTimer: number | null = null;
let adminGlowTimer: number | null = null;
let peerHeartbeatTimer = 0;

stage.attachHover(diorama.pickables, handleHover);

btnPrev.addEventListener("click", () => {
  pauseAutoplayIfActive();
  goToChapter((state.chapterIndex - 1 + CHAPTERS.length) % CHAPTERS.length);
});

btnNext.addEventListener("click", () => {
  pauseAutoplayIfActive();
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

btnAutoplay.addEventListener("click", () => {
  state.autoplay = !state.autoplay;
  syncTopbarButtons();
  if (state.autoplay) {
    scheduleAutoplayTick();
  } else {
    clearAutoplayTimer();
  }
});

window.addEventListener("keydown", (event) => {
  if (event.key === "ArrowRight") {
    pauseAutoplayIfActive();
    goToChapter((state.chapterIndex + 1) % CHAPTERS.length);
  } else if (event.key === "ArrowLeft") {
    pauseAutoplayIfActive();
    goToChapter((state.chapterIndex - 1 + CHAPTERS.length) % CHAPTERS.length);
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
  if (peerHeartbeatTimer > 2.4 && state.chapterIndex === 4) {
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
  hoverHint.textContent = strings.hoverHint;
  autoplayLabel.textContent = strings.autoTour;
  btnLang.textContent = strings.langSwitch;

  renderChapterCaption();
  renderStepper(stepperPills, state.chapterIndex, state.locale, (nextIndex) => {
    pauseAutoplayIfActive();
    goToChapter(nextIndex);
  });
  updateRevisionBadge();
  renderSlackAlert(slackToast, state.alertMachineId, state.alertReporter, state.locale);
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
  state.alertReporter = "";
  renderHoverCard(hoverCard, null, state.secrets, state.locale, 0, 0);
  renderSlackAlert(slackToast, null, "", state.locale);

  applyChapterTopology(index);

  renderChapterCaption();
  renderStepper(stepperPills, index, state.locale, (nextIndex) => {
    pauseAutoplayIfActive();
    goToChapter(nextIndex);
  });
  syncTopbarButtons();
  updateRevisionBadge();

  if (state.autoplay) {
    scheduleAutoplayTick();
  }
}

function setAppMachinesStatus(app: FlyApp, status: MachineStatus, active = true): void {
  for (const machine of app.machines) {
    machine.active = active;
    machine.status = status;
    machine.vaultVersion = state.vaultVersion;
  }
}

function applyChapterTopology(index: number): void {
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
      runDeploymentDemo();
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

  state.adminActive = false;
  hogvaults.active = false;
  mos.active = true;
  mosThird.active = true;
  rnr.active = true;
  prosus.active = true;
  angelux.active = true;

  scheduleChapterTimer(600, () => {
    runMachineAlertDemo();
  });
}

function runMachineAlertDemo(): void {
  const visitId = chapterVisitId;
  clearChapterTimers();
  state.alertMachineId = null;
  state.alertReporter = "";
  renderSlackAlert(slackToast, null, "", state.locale);

  const rnr = findAppById("rnr-uriwake");
  const failingMachine = rnr.machines.find((machine) => machine.id === "rnr-nrt-b")!;
  setAppMachinesStatus(rnr, "running", true);
  updateRevisionBadge();

  // 1. Machine goes offline
  scheduleChapterTimer(400, () => {
    failingMachine.status = "offline";
    triggerMachinePulse(diorama, failingMachine.id, 0xdc2626);
    updateRevisionBadge();
  });

  // 2. Neighboring peers send probe orbs to check on the offline machine
  scheduleChapterTimer(1050, () => {
    spawnPacket(packets, diorama, "ec-mos-jp-gift-app", "rnr-uriwake", {
      colorHex: 0xd97706,
      speed: 0.9,
      onArrive: () => {
        if (chapterVisitId !== visitId) {
          return;
        }

        triggerMachinePulse(diorama, failingMachine.id, 0xdc2626);
        const mos = findAppById("ec-mos-jp-gift-app");
        for (const machine of mos.machines) {
          if (machine.active) {
            triggerMachinePulse(diorama, machine.id, 0xd97706);
          }
        }

        // 3. No response confirmed -> peer sends Slack alert directly
        state.alertMachineId = failingMachine.id;
        state.alertReporter = "rnr-uriwake";
        renderSlackAlert(slackToast, state.alertMachineId, state.alertReporter, state.locale);
      },
    });

    spawnPacket(packets, diorama, "prosusshop-jp-app", "rnr-uriwake", {
      colorHex: 0xd97706,
      speed: 0.85,
      onArrive: () => {
        if (chapterVisitId !== visitId) {
          return;
        }

        const prosus = findAppById("prosusshop-jp-app");
        for (const machine of prosus.machines) {
          if (machine.active) {
            triggerMachinePulse(diorama, machine.id, 0xd97706);
          }
        }
      },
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

function runDeploymentDemo(): void {
  clearChapterTimers();
  const mos = findAppById("ec-mos-jp-gift-app");

  setAppMachinesStatus(mos, "offline", false);
  updateRevisionBadge();

  scheduleChapterTimer(900, () => {
    setAppMachinesStatus(mos, "booting", true);
    updateRevisionBadge();
  });

  scheduleChapterTimer(1850, () => {
    const versionColorHex = vaultVersionToNumber(state.vaultVersion);
    spawnPacket(packets, diorama, "rnr-uriwake", "ec-mos-jp-gift-app", {
      colorHex: versionColorHex,
      speed: 0.9,
      onArrive: () => {
        setAppMachinesStatus(mos, "running", true);
        updateRevisionBadge();
        for (const machine of mos.machines) {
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

function joinAppToMesh(appId: Exclude<AppId, "ec-mos-jp-gift-app">, seedPeer: IdentityId): void {
  const visitId = chapterVisitId;
  const app = findAppById(appId);
  app.active = true;
  setAppMachinesStatus(app, "booting", true);
  updateRevisionBadge();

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

function toggleAdminLaptop(): void {
  state.adminActive = !state.adminActive;
  if (!state.adminActive) {
    spawnPeerHeartbeat();
  }

  renderChapterCaption();
}

function getChapterActionLabel(action: ChapterAction | null): string | null {
  if (action === null) {
    return null;
  }

  const strings = t(state.locale);

  if (action.id === "rotate-target") {
    return strings.actionUpdateRnr;
  }

  if (action.id === "toggle-laptop") {
    if (state.adminActive) {
      return strings.actionCloseLaptop;
    }

    return strings.actionOpenLaptop;
  }

  if (action.id === "replay-deploy") {
    return strings.actionReplayDeploy;
  }

  if (action.id === "replay-outage") {
    return strings.actionReplayOutage;
  }

  return strings.actionReplayAlert;
}

function renderChapterCaption(): void {
  const chapter = CHAPTERS[state.chapterIndex];
  renderCurrentCaption(
    focusCaption,
    state.chapterIndex,
    state.locale,
    getChapterActionLabel(chapter.action),
    () => {
      if (chapter.action) {
        handleChapterAction(chapter.action);
      }
    },
  );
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
    runDeploymentDemo();
    return;
  }

  if (action.id === "replay-outage") {
    runStaggeredOutage();
    return;
  }

  if (action.id === "replay-alert") {
    runMachineAlertDemo();
  }
}

function handleHover(pick: PickResult | null, clientX: number, clientY: number): void {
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

        for (const neighbor of GOSSIP_NEIGHBORS[appId]) {
          deliverToApp(neighbor, appId);
        }
      },
    });
  };

  deliverToApp("ec-mos-jp-gift-app", "admin-browser");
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
  const pairs: Array<[IdentityId, IdentityId]> = [
    ["ec-mos-jp-gift-app", "rnr-uriwake"],
    ["rnr-uriwake", "prosusshop-jp-app"],
    ["prosusshop-jp-app", "angelux-app"],
    ["angelux-app", "ec-mos-jp-gift-app"],
  ];

  const [from, to] = pairs[Math.floor(Math.random() * pairs.length)];
  spawnPacket(packets, diorama, from, to, {
    colorHex: vaultVersionToNumber(state.vaultVersion),
    speed: 0.7,
  });
}

function syncTopbarButtons(): void {
  btnAutoplay.classList.toggle("is-active", state.autoplay);
  btnAutoplay.setAttribute("aria-pressed", String(state.autoplay));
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

function pauseAutoplayIfActive(): void {
  if (!state.autoplay) {
    return;
  }

  state.autoplay = false;
  clearAutoplayTimer();
  syncTopbarButtons();
}

function scheduleAutoplayTick(): void {
  clearAutoplayTimer();
  autoplayTimer = window.setTimeout(() => {
    if (state.autoplay) {
      goToChapter((state.chapterIndex + 1) % CHAPTERS.length);
    }
  }, 9000);
}

function clearAutoplayTimer(): void {
  if (autoplayTimer !== null) {
    window.clearTimeout(autoplayTimer);
    autoplayTimer = null;
  }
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
