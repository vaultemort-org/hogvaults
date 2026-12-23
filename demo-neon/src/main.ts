import "./styles.css";
import { CHAPTERS, type ChapterAction } from "./data/chapters";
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
  renderFocusCaption,
  renderHoverCard,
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
  chapterIndex: number;
  vaultVersion: number;
  apps: FlyApp[];
  secrets: VaultSecret[];
  adminActive: boolean;
  hoveredIdentity: IdentityId | null;
  autoplay: boolean;
};

const stageContainer = mustGetElement("stage-container");
const labelsLayer = mustGetElement("labels-layer");
const hoverCard = mustGetElement("hover-card");
const focusCaption = mustGetElement("focus-caption");
const stepperPills = mustGetElement("stepper-pills");
const revisionBadge = mustGetElement("vault-revision-badge");
const btnAutoplay = mustGetElement("btn-autoplay") as HTMLButtonElement;
const btnPrev = mustGetElement("btn-prev") as HTMLButtonElement;
const btnNext = mustGetElement("btn-next") as HTMLButtonElement;

const state: PresentationState = {
  chapterIndex: 0,
  vaultVersion: INITIAL_VAULT_VERSION,
  apps: createInitialApps(),
  secrets: createInitialSecrets(),
  adminActive: false,
  hoveredIdentity: null,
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

btnAutoplay.addEventListener("click", () => {
  state.autoplay = !state.autoplay;
  syncTopbarButtons();
  if (state.autoplay) {
    scheduleAutoplayTick();
    setLiveComment("Auto Tour", "Advancing automatically every 9 seconds — click Auto Tour to pause.");
  } else {
    clearAutoplayTimer();
    renderChapterCaption();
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
  );
}

requestAnimationFrame(animate);

// support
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
  renderHoverCard(hoverCard, null, state.secrets, 0, 0);

  applyChapterTopology(index);

  renderChapterCaption();
  renderStepper(stepperPills, index, (nextIndex) => {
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
      setLiveComment(
        "Admin Laptop Closed",
        "The laptop is offline, yet all 4 apps keep running and syncing directly with each other.",
      );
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

  // Chapter 8: Periodic hogvaults backup node appearing, fetching, storing, and disconnecting in infinite cycles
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
}

function addMosThirdMachine(): void {
  const mos = findAppById("ec-mos-jp-gift-app");
  const mosThird = mos.machines.find((machine) => machine.id === "ec-mos-nrt-c")!;

  mosThird.active = true;
  mosThird.status = "running";
  mosThird.vaultVersion = state.vaultVersion;
  updateRevisionBadge();

  triggerMachinePulse(diorama, mosThird.id, vaultVersionToNumber(state.vaultVersion));
  setLiveComment(
    "Scaled Up · 3 Machines",
    "The new machine copied the locked vault from its neighbors and unlocked its secrets automatically.",
  );
}

function runDeploymentDemo(): void {
  clearChapterTimers();
  const mos = findAppById("ec-mos-jp-gift-app");

  setAppMachinesStatus(mos, "offline", false);
  updateRevisionBadge();
  setLiveComment(
    "Deploying · ec-mos-jp-gift-app",
    "Old machines are shutting down as a new version of ec-mos-jp-gift-app deploys.",
  );

  scheduleChapterTimer(900, () => {
    setAppMachinesStatus(mos, "booting", true);
    updateRevisionBadge();
    setLiveComment(
      "New Machines Online",
      "Three brand-new empty machines started up — waiting to receive the locked vault from peers.",
    );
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

        setLiveComment(
          `Vault Synced · v${state.vaultVersion}`,
          "Peers automatically sent the latest locked vault to the new machines, and ec-mos-jp-gift-app is live.",
        );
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

      if (step < outageOrder.length - 1) {
        setLiveComment(
          `App Offline · ${app.name}`,
          `${app.name} went offline, while the remaining apps still keep the vault alive.`,
          true,
        );
      } else {
        setLiveComment(
          "Mesh Dead · 0 Online Peers",
          "The last app went offline — with nobody left online, the mesh cannot share the vault anymore.",
          true,
        );
      }
    });
  });
}

function runBackupCycle(): void {
  const hogvaults = findAppById("hogvaults");
  const versionColorHex = vaultVersionToNumber(state.vaultVersion);

  // 1. Appear & connect
  hogvaults.active = true;
  setAppMachinesStatus(hogvaults, "booting", true);
  updateRevisionBadge();
  setLiveComment(
    "Backup Connecting · hogvaults",
    "The hogvaults backup server wakes up and connects to fetch the latest locked vault.",
  );

  // 2. Fetch vault from live app
  scheduleChapterTimer(950, () => {
    spawnPacket(packets, diorama, "ec-mos-jp-gift-app", "hogvaults", {
      colorHex: versionColorHex,
      speed: 0.9,
      onArrive: () => {
        if (state.chapterIndex !== 7) {
          return;
        }

        // 3. Store locked vault
        setAppMachinesStatus(hogvaults, "running", true);
        updateRevisionBadge();
        for (const machine of hogvaults.machines) {
          triggerMachinePulse(diorama, machine.id, versionColorHex);
        }

        setLiveComment(
          `Backup Stored · v${state.vaultVersion}`,
          "hogvaults saved the locked vault (reading 0 secrets) so it stays safe even if every app goes down.",
        );
      },
    });
  });

  // 4. Disconnect
  scheduleChapterTimer(3500, () => {
    hogvaults.active = false;
    updateRevisionBadge();
    setLiveComment(
      "Backup Disconnected",
      "Backup saved — hogvaults disconnects until the next automatic sync cycle.",
    );
  });

  // 5. Repeat infinitely while on Step 8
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

  setLiveComment(
    `Joining · ${app.name}`,
    `${app.name} started with empty machines and is waiting for the locked vault from peers.`,
  );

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

        setLiveComment(
          `Synced · ${app.name}`,
          `${app.name} received the locked vault — hover any app to see which secret paths it can read.`,
        );
      },
    });
  });
}

function toggleAdminLaptop(): void {
  state.adminActive = !state.adminActive;
  if (state.adminActive) {
    setLiveComment(
      "Admin Laptop Open",
      "The admin laptop is connected and ready to make changes.",
    );
  } else {
    spawnPeerHeartbeat();
    setLiveComment(
      "Admin Laptop Closed",
      "The laptop is offline, yet all 4 apps keep running and syncing directly with each other.",
    );
  }
}

function getChapterActionLabel(action: ChapterAction | null): string | null {
  if (action === null) {
    return null;
  }

  if (action.id === "toggle-laptop") {
    if (state.adminActive) {
      return "Close Admin Laptop";
    }

    return "Open Admin Laptop";
  }

  return action.label;
}

function renderChapterCaption(): void {
  const chapter = CHAPTERS[state.chapterIndex];
  renderFocusCaption(
    focusCaption,
    {
      tag: chapter.tag,
      comment: chapter.comment,
      actionLabel: getChapterActionLabel(chapter.action),
      tone: "default",
    },
    () => {
      if (chapter.action) {
        handleChapterAction(chapter.action);
      }
    },
  );
}

function setLiveComment(tag: string, comment: string, isAlert = false): void {
  const chapter = CHAPTERS[state.chapterIndex];
  let tone: "live" | "alert" = "live";
  if (isAlert) {
    tone = "alert";
  }

  renderFocusCaption(
    focusCaption,
    {
      tag,
      comment,
      actionLabel: getChapterActionLabel(chapter.action),
      tone,
    },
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
  renderHoverCard(hoverCard, nextIdentity, state.secrets, clientX, clientY);
}

function triggerSecretRotation(targetAppId: Exclude<AppId, "hogvaults">): void {
  const visitId = chapterVisitId;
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

  setLiveComment(
    `Updated · Vault v${nextVersion}`,
    `The admin laptop locked a new secret for ${targetApp.name} (v${nextVersion}) and sent it into the network.`,
  );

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
        applyRevisionToApp(appId, targetAppId, nextVersion, versionColorHex, visitId);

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
  visitId: number,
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
    const activeCount = app.machines.filter((machine) => machine.active).length;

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

    if (app.id === changedAppId && chapterVisitId === visitId) {
      setLiveComment(
        `Restarting · ${app.name}`,
        `Only ${app.name} (${activeCount} machines) restarts with the new secret while every other app stays online.`,
      );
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

  let appWord = "Apps";
  if (onlineApps === 1) {
    appWord = "App";
  }

  revisionBadge.textContent = `Vault v${state.vaultVersion} · ${onlineApps} Online ${appWord} · ${onlineMachines} Machines`;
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
