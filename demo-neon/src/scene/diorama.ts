import * as THREE from "three";
import {
  MESH_LINKS,
  SPECIAL_NODES,
  type AppId,
  type FlyApp,
  type FlyMachine,
  type IdentityId,
  type MeshLink,
} from "../data/topology";
import {
  TABLE_COLOR,
  createAccentMaterial,
  createAluminumMaterial,
  createBrassMaterial,
  createGlassVaultMaterial,
  createMachineChassisMaterial,
  createMachineTopMaterial,
  createPlinthBaseMaterial,
  createPlinthTrayMaterial,
  createStatusLedMaterial,
  statusToLedColor,
  vaultVersionToNumber,
} from "./materials";

export type MachineVisual = {
  machineId: string;
  appId: AppId;
  group: THREE.Group;
  chassisGroup: THREE.Group;
  chassisMaterial: THREE.MeshStandardMaterial;
  ledMaterial: THREE.MeshStandardMaterial;
  vaultCore: THREE.Mesh;
  vaultMaterial: THREE.MeshPhysicalMaterial;
  haloMesh: THREE.Mesh;
  haloMaterial: THREE.MeshBasicMaterial;
  pulseTimer: number;
  pulseColor: number;
  presenceProgress: number;
};

export type AppPlinthVisual = {
  appId: AppId;
  group: THREE.Group;
  accentMaterial: THREE.MeshStandardMaterial;
  baseMaterial: THREE.MeshStandardMaterial;
  anchorWorld: THREE.Vector3;
  labelWorld: THREE.Vector3;
  presenceProgress: number;
};

export type MeshArcVisual = {
  link: MeshLink;
  curve: THREE.QuadraticBezierCurve3;
  mesh: THREE.Mesh;
  material: THREE.MeshStandardMaterial;
};

export type DioramaScene = {
  rootGroup: THREE.Group;
  appPlinths: Map<AppId, AppPlinthVisual>;
  machines: Map<string, MachineVisual>;
  meshArcs: MeshArcVisual[];
  nodeAnchors: Map<IdentityId, THREE.Vector3>;
  labelAnchors: Map<IdentityId, THREE.Vector3>;
  adminGroup: THREE.Group;
  adminPresenceProgress: number;
  adminScreenMaterial: THREE.MeshStandardMaterial;
  adminHaloMesh: THREE.Mesh;
  pickables: THREE.Object3D[];
};

const ARC_STYLES: Record<MeshLink["kind"], { radius: number; color: number; opacity: number }> = {
  "wasm-p2p": { radius: 0.032, color: 0xc27803, opacity: 0.65 },
  "trust-anchor": { radius: 0.022, color: 0x8c7355, opacity: 0.42 },
  p2p: { radius: 0.026, color: 0x78716c, opacity: 0.42 },
};

export function buildDiorama(apps: FlyApp[]): DioramaScene {
  const rootGroup = new THREE.Group();
  const appPlinths = new Map<AppId, AppPlinthVisual>();
  const machines = new Map<string, MachineVisual>();
  const nodeAnchors = new Map<IdentityId, THREE.Vector3>();
  const labelAnchors = new Map<IdentityId, THREE.Vector3>();
  const pickables: THREE.Object3D[] = [];

  rootGroup.add(buildDraftingTable());

  for (const app of apps) {
    const plinth = buildAppPlinth(app, machines, pickables);
    rootGroup.add(plinth.group);
    appPlinths.set(app.id, plinth);
    nodeAnchors.set(app.id, plinth.anchorWorld.clone());
    labelAnchors.set(app.id, plinth.labelWorld.clone());
  }

  const adminBuilt = buildAdminBrowserStation(pickables);
  adminBuilt.group.visible = false;
  rootGroup.add(adminBuilt.group);
  nodeAnchors.set("admin-browser", adminBuilt.anchorWorld);
  labelAnchors.set("admin-browser", adminBuilt.labelWorld);

  const meshArcs = buildMeshArcs(nodeAnchors);
  for (const arc of meshArcs) {
    rootGroup.add(arc.mesh);
  }

  return {
    rootGroup,
    appPlinths,
    machines,
    meshArcs,
    nodeAnchors,
    labelAnchors,
    adminGroup: adminBuilt.group,
    adminPresenceProgress: 0,
    adminScreenMaterial: adminBuilt.screenMaterial,
    adminHaloMesh: adminBuilt.haloMesh,
    pickables,
  };
}

export function updateMachineVisuals(
  diorama: DioramaScene,
  apps: FlyApp[],
  adminActive: boolean,
  xrayIdentity: IdentityId | null,
  hogvaultsOffline: boolean,
  dt: number,
  elapsed: number,
): void {
  const activeIdentity = new Set<IdentityId>();
  if (adminActive) {
    activeIdentity.add("admin-browser");
  }

  let targetAdminPresence = 0;
  if (adminActive) {
    targetAdminPresence = 1;
  }

  diorama.adminPresenceProgress +=
    (targetAdminPresence - diorama.adminPresenceProgress) * Math.min(1, dt * 6);
  diorama.adminGroup.visible = diorama.adminPresenceProgress > 0.02;
  diorama.adminGroup.position.y = -(1 - diorama.adminPresenceProgress) * 1.1;
  const adminScale = 0.72 + diorama.adminPresenceProgress * 0.28;
  diorama.adminGroup.scale.setScalar(adminScale);

  const onlineIdentity = new Set<IdentityId>();
  if (adminActive) {
    onlineIdentity.add("admin-browser");
  }

  for (const app of apps) {
    if (app.active) {
      activeIdentity.add(app.id);
      const anyMachineOnline = app.machines.some(
        (machine) => machine.active && machine.status !== "offline",
      );
      if (anyMachineOnline) {
        onlineIdentity.add(app.id);
      }
    }

    const plinth = diorama.appPlinths.get(app.id);
    if (plinth) {
      let targetPresence = 0;
      if (app.active) {
        targetPresence = 1;
      }

      plinth.presenceProgress += (targetPresence - plinth.presenceProgress) * Math.min(1, dt * 6);
      plinth.group.visible = plinth.presenceProgress > 0.02;
      plinth.group.position.y = app.position[1] - (1 - plinth.presenceProgress) * 1.1;
      const plinthScale = 0.72 + plinth.presenceProgress * 0.28;
      plinth.group.scale.setScalar(plinthScale);

      const isHighlighted =
        xrayIdentity === null ||
        xrayIdentity === "admin-browser" ||
        xrayIdentity === "root" ||
        xrayIdentity === app.id;
      const appOffline = !onlineIdentity.has(app.id);
      const isDimmed = (app.id === "hogvaults" && hogvaultsOffline) || appOffline || !isHighlighted;

      if (isDimmed) {
        plinth.baseMaterial.color.setHex(0xe4e0d8);
      } else {
        plinth.baseMaterial.color.setHex(0xfbfaf7);
      }
    }

    for (const machine of app.machines) {
      const visual = diorama.machines.get(machine.id);
      if (!visual) {
        continue;
      }

      let targetMachinePresence = 0;
      if (app.active && machine.active) {
        targetMachinePresence = 1;
      }

      visual.presenceProgress +=
        (targetMachinePresence - visual.presenceProgress) * Math.min(1, dt * 7);
      visual.group.visible = visual.presenceProgress > 0.02;
      const machineScale = 0.4 + visual.presenceProgress * 0.6;
      visual.group.scale.setScalar(machineScale);
      visual.group.position.y = 0.34 + (1 - visual.presenceProgress) * 0.9;

      const ledHex = statusToLedColor(machine.status);
      visual.ledMaterial.color.setHex(ledHex);
      visual.ledMaterial.emissive.setHex(ledHex);

      // Tint the machine body and glass vault cylinder to reflect its local vault version
      if (machine.status === "offline") {
        visual.chassisMaterial.color.lerp(new THREE.Color(0x646973), Math.min(1, dt * 6));
        visual.vaultMaterial.color.lerp(new THREE.Color(0x94a3b8), Math.min(1, dt * 6));
      } else if (machine.status === "booting") {
        visual.chassisMaterial.color.lerp(new THREE.Color(0x8a909b), Math.min(1, dt * 7));
        visual.vaultMaterial.color.lerp(new THREE.Color(0xe5e7eb), Math.min(1, dt * 7));
      } else {
        const versionColor = new THREE.Color(vaultVersionToNumber(machine.vaultVersion));
        const serverBodyColor = versionColor.clone().multiplyScalar(0.55);
        visual.chassisMaterial.color.lerp(serverBodyColor, Math.min(1, dt * 6));
        visual.vaultMaterial.color.lerp(versionColor, Math.min(1, dt * 6));
      }

      if (machine.status === "offline") {
        visual.ledMaterial.emissiveIntensity = 0.12;
      } else if (machine.status === "restarting") {
        visual.ledMaterial.emissiveIntensity = 1.4;
      } else {
        visual.ledMaterial.emissiveIntensity = 0.85;
      }

      let targetLift = 0;
      if (machine.status === "restarting") {
        targetLift = 0.42 + Math.sin(elapsed * 12) * 0.06;
      } else if (machine.status === "verifying") {
        targetLift = 0.16;
      }

      visual.chassisGroup.position.y += (targetLift - visual.chassisGroup.position.y) * Math.min(1, dt * 8);

      if (machine.status === "running" || machine.status === "unchanged") {
        visual.vaultCore.rotation.y += dt * 0.35;
      } else if (machine.status === "restarting" || machine.status === "verifying") {
        visual.vaultCore.rotation.y += dt * 2.8;
      }

      if (visual.pulseTimer > 0) {
        visual.pulseTimer = Math.max(0, visual.pulseTimer - dt * 1.45);
        const progress = 1 - visual.pulseTimer;
        const scale = 0.85 + progress * 1.65;
        visual.haloMesh.scale.set(scale, scale, 1);
        visual.haloMaterial.color.setHex(visual.pulseColor);
        visual.haloMaterial.opacity = Math.sin(progress * Math.PI) * 0.85;
        visual.haloMesh.visible = true;
      } else {
        visual.haloMesh.visible = false;
      }
    }
  }

  const adminPulse = 1 + Math.sin(elapsed * 2.2) * 0.04;
  diorama.adminHaloMesh.scale.set(adminPulse, adminPulse, 1);

  for (const arc of diorama.meshArcs) {
    const bothEndpointsActive =
      activeIdentity.has(arc.link.from) && activeIdentity.has(arc.link.to);
    arc.mesh.visible = bothEndpointsActive;
    if (!bothEndpointsActive) {
      continue;
    }

    const involvesOfflineNode =
      !onlineIdentity.has(arc.link.from) ||
      !onlineIdentity.has(arc.link.to) ||
      (hogvaultsOffline && (arc.link.from === "hogvaults" || arc.link.to === "hogvaults"));

    if (involvesOfflineNode) {
      arc.material.opacity = 0.08;
      arc.material.color.setHex(0xb8b2a6);
      continue;
    }

    if (arc.link.kind === "trust-anchor") {
      arc.material.opacity = 0.42;
      arc.material.color.setHex(0x8c7355);
      continue;
    }

    if (xrayIdentity && xrayIdentity !== "admin-browser" && xrayIdentity !== "root") {
      const touchesFocus = arc.link.from === xrayIdentity || arc.link.to === xrayIdentity;
      if (touchesFocus) {
        arc.material.opacity = 0.65;
        arc.material.color.setHex(0x15803d);
      } else {
        arc.material.opacity = 0.12;
        arc.material.color.setHex(0xa8a29e);
      }
    } else {
      const style = ARC_STYLES[arc.link.kind];
      arc.material.opacity = style.opacity;
      arc.material.color.setHex(style.color);
    }
  }
}

export function addAppToDiorama(diorama: DioramaScene, app: FlyApp): void {
  const plinth = buildAppPlinth(app, diorama.machines, diorama.pickables);
  plinth.presenceProgress = 0;
  plinth.group.visible = false;
  diorama.rootGroup.add(plinth.group);
  diorama.appPlinths.set(app.id, plinth);
  diorama.nodeAnchors.set(app.id, plinth.anchorWorld.clone());
  diorama.labelAnchors.set(app.id, plinth.labelWorld.clone());

  // Connect this new app to every existing Fly.io app in the diorama
  for (const existingId of diorama.appPlinths.keys()) {
    if (existingId === app.id) {
      continue;
    }

    const arc = buildSingleMeshArc(diorama.nodeAnchors, {
      from: existingId,
      to: app.id,
      kind: "p2p",
    });
    if (arc) {
      diorama.meshArcs.push(arc);
      diorama.rootGroup.add(arc.mesh);
    }
  }
}

export function removeAppFromDiorama(diorama: DioramaScene, appId: AppId): void {
  const plinth = diorama.appPlinths.get(appId);
  if (plinth) {
    diorama.rootGroup.remove(plinth.group);
    diorama.appPlinths.delete(appId);
  }

  diorama.nodeAnchors.delete(appId);
  diorama.labelAnchors.delete(appId);

  for (const [machineId, visual] of Array.from(diorama.machines.entries())) {
    if (visual.appId === appId) {
      diorama.machines.delete(machineId);
    }
  }

  for (let index = diorama.pickables.length - 1; index >= 0; index -= 1) {
    const data = diorama.pickables[index].userData as { appId?: string };
    if (data.appId === appId) {
      diorama.pickables.splice(index, 1);
    }
  }

  for (let index = diorama.meshArcs.length - 1; index >= 0; index -= 1) {
    const arc = diorama.meshArcs[index];
    if (arc.link.from === appId || arc.link.to === appId) {
      diorama.rootGroup.remove(arc.mesh);
      arc.mesh.geometry.dispose();
      arc.material.dispose();
      diorama.meshArcs.splice(index, 1);
    }
  }
}

export function triggerMachinePulse(
  diorama: DioramaScene,
  machineId: string,
  colorHex: number,
): void {
  const visual = diorama.machines.get(machineId);
  if (!visual) {
    return;
  }

  visual.pulseColor = colorHex;
  visual.pulseTimer = 1.0;
}

// support
function buildDraftingTable(): THREE.Group {
  const group = new THREE.Group();

  const floorGeometry = new THREE.PlaneGeometry(76, 76);
  const floorMaterial = new THREE.MeshStandardMaterial({
    color: TABLE_COLOR,
    roughness: 0.94,
    metalness: 0.02,
  });

  const floor = new THREE.Mesh(floorGeometry, floorMaterial);
  floor.rotation.x = -Math.PI / 2;
  floor.position.y = -0.02;
  floor.receiveShadow = true;
  group.add(floor);

  const grid = new THREE.GridHelper(46, 46, 0xd4cfc3, 0xe1ddd3);
  grid.position.y = -0.01;
  const gridMaterials = Array.isArray(grid.material) ? grid.material : [grid.material];
  for (const material of gridMaterials) {
    material.transparent = true;
    material.opacity = 0.55;
  }

  group.add(grid);

  const ringGeometry = new THREE.RingGeometry(8.85, 8.92, 96);
  const ringMaterial = new THREE.MeshBasicMaterial({
    color: 0xcbc5b7,
    side: THREE.DoubleSide,
    transparent: true,
    opacity: 0.6,
  });

  const ring = new THREE.Mesh(ringGeometry, ringMaterial);
  ring.rotation.x = -Math.PI / 2;
  ring.position.set(1.2, 0.002, -0.6);
  group.add(ring);

  // Subtle Vaultemort watermark on the architectural table
  const watermarkTexture = createWatermarkTexture("./vaultemort-logo.png");
  const watermarkGeometry = new THREE.PlaneGeometry(5.2, 3.9);
  const watermarkMaterial = new THREE.MeshBasicMaterial({
    map: watermarkTexture,
    transparent: true,
    opacity: 0.08,
    depthWrite: false,
  });
  const watermark = new THREE.Mesh(watermarkGeometry, watermarkMaterial);
  watermark.rotation.x = -Math.PI / 2;
  watermark.position.set(1.2, 0.003, -0.6);
  group.add(watermark);

  return group;
}

function createRoundedBoxGeometry(width: number, height: number, depth: number, radius: number): THREE.ExtrudeGeometry {
  const shape = new THREE.Shape();
  const halfWidth = width / 2;
  const halfDepth = depth / 2;
  const cornerRadius = Math.min(radius, halfWidth * 0.45, halfDepth * 0.45);

  shape.moveTo(-halfWidth + cornerRadius, -halfDepth);
  shape.lineTo(halfWidth - cornerRadius, -halfDepth);
  shape.quadraticCurveTo(halfWidth, -halfDepth, halfWidth, -halfDepth + cornerRadius);
  shape.lineTo(halfWidth, halfDepth - cornerRadius);
  shape.quadraticCurveTo(halfWidth, halfDepth, halfWidth - cornerRadius, halfDepth);
  shape.lineTo(-halfWidth + cornerRadius, halfDepth);
  shape.quadraticCurveTo(-halfWidth, halfDepth, -halfWidth, halfDepth - cornerRadius);
  shape.lineTo(-halfWidth, -halfDepth + cornerRadius);
  shape.quadraticCurveTo(-halfWidth, -halfDepth, -halfWidth + cornerRadius, -halfDepth);

  const geometry = new THREE.ExtrudeGeometry(shape, {
    depth: height,
    bevelEnabled: true,
    bevelThickness: 0.04,
    bevelSize: 0.04,
    bevelSegments: 3,
  });

  geometry.rotateX(-Math.PI / 2);
  geometry.center();
  return geometry;
}

function buildAppPlinth(
  app: FlyApp,
  machinesMap: Map<string, MachineVisual>,
  pickables: THREE.Object3D[],
): AppPlinthVisual {
  const group = new THREE.Group();
  group.position.set(app.position[0], app.position[1], app.position[2]);

  const [width, depth] = app.plinthSize;
  const baseMaterial = createPlinthBaseMaterial();
  const accentMaterial = createAccentMaterial(app.accentHex);

  const baseGeometry = createRoundedBoxGeometry(width, 0.26, depth, 0.26);
  const baseMesh = new THREE.Mesh(baseGeometry, baseMaterial);
  baseMesh.position.y = 0.14;
  baseMesh.castShadow = true;
  baseMesh.receiveShadow = true;
  baseMesh.userData = { kind: "app", appId: app.id };
  group.add(baseMesh);
  pickables.push(baseMesh);

  const trayGeometry = createRoundedBoxGeometry(width - 0.34, 0.06, depth - 0.34, 0.16);
  const trayMesh = new THREE.Mesh(trayGeometry, createPlinthTrayMaterial());
  trayMesh.position.y = 0.28;
  trayMesh.receiveShadow = true;
  group.add(trayMesh);

  const barGeometry = new THREE.BoxGeometry(width - 0.52, 0.07, 0.1);
  const barMesh = new THREE.Mesh(barGeometry, accentMaterial);
  barMesh.position.set(0, 0.26, depth / 2 - 0.08);
  group.add(barMesh);

  for (const machine of app.machines) {
    const machineVisual = buildMachineUnit(machine, app.accentHex, pickables);
    group.add(machineVisual.group);
    machinesMap.set(machine.id, machineVisual);
  }

  const anchorWorld = new THREE.Vector3(app.position[0], 0.95, app.position[2]);
  const labelWorld = new THREE.Vector3(app.position[0], 2.15, app.position[2]);

  let initialPresence = 0;
  if (app.active) {
    initialPresence = 1;
  }

  group.visible = app.active;

  return {
    appId: app.id,
    group,
    accentMaterial,
    baseMaterial,
    anchorWorld,
    labelWorld,
    presenceProgress: initialPresence,
  };
}

function buildMachineUnit(
  machine: FlyMachine,
  accentHex: string,
  pickables: THREE.Object3D[],
): MachineVisual {
  const group = new THREE.Group();
  group.position.set(machine.offsetX, 0.34, machine.offsetZ);

  const chassisGroup = new THREE.Group();
  group.add(chassisGroup);

  const chassisMaterial = createMachineChassisMaterial();
  const topMaterial = createMachineTopMaterial();

  const bodyGeometry = createRoundedBoxGeometry(0.96, 0.68, 1.18, 0.12);
  const bodyMesh = new THREE.Mesh(bodyGeometry, chassisMaterial);
  bodyMesh.position.y = 0.38;
  bodyMesh.castShadow = true;
  bodyMesh.receiveShadow = true;
  bodyMesh.userData = { kind: "machine", machineId: machine.id, appId: machine.appId };
  chassisGroup.add(bodyMesh);
  pickables.push(bodyMesh);

  const plateGeometry = new THREE.BoxGeometry(0.84, 0.05, 1.02);
  const plateMesh = new THREE.Mesh(plateGeometry, topMaterial);
  plateMesh.position.y = 0.74;
  chassisGroup.add(plateMesh);

  const finGeometry = new THREE.BoxGeometry(0.68, 0.03, 0.04);
  for (let index = 0; index < 4; index += 1) {
    const fin = new THREE.Mesh(finGeometry, chassisMaterial);
    fin.position.set(0, 0.78, -0.34 + index * 0.11);
    chassisGroup.add(fin);
  }

  const ledMaterial = createStatusLedMaterial(statusToLedColor(machine.status));
  const ledGeometry = new THREE.BoxGeometry(0.54, 0.065, 0.05);
  const ledMesh = new THREE.Mesh(ledGeometry, ledMaterial);
  ledMesh.position.set(0, 0.42, 0.61);
  chassisGroup.add(ledMesh);

  const vaultMaterial = createGlassVaultMaterial(accentHex);
  const vaultGeometry = new THREE.CylinderGeometry(0.18, 0.18, 0.36, 20);
  const vaultCore = new THREE.Mesh(vaultGeometry, vaultMaterial);
  vaultCore.position.set(0, 0.96, 0.24);
  vaultCore.castShadow = true;
  chassisGroup.add(vaultCore);

  const capGeometry = new THREE.CylinderGeometry(0.19, 0.19, 0.045, 20);
  const capMesh = new THREE.Mesh(capGeometry, createBrassMaterial());
  capMesh.position.set(0, 1.15, 0.24);
  chassisGroup.add(capMesh);

  const haloGeometry = new THREE.RingGeometry(0.56, 0.68, 36);
  const haloMaterial = new THREE.MeshBasicMaterial({
    color: 0x16a34a,
    side: THREE.DoubleSide,
    transparent: true,
    opacity: 0,
  });

  const haloMesh = new THREE.Mesh(haloGeometry, haloMaterial);
  haloMesh.rotation.x = -Math.PI / 2;
  haloMesh.position.y = 0.04;
  haloMesh.visible = false;
  group.add(haloMesh);

  let initialMachinePresence = 0;
  if (machine.active) {
    initialMachinePresence = 1;
  }

  group.visible = machine.active;

  return {
    machineId: machine.id,
    appId: machine.appId,
    group,
    chassisGroup,
    chassisMaterial,
    ledMaterial,
    vaultCore,
    vaultMaterial,
    haloMesh,
    haloMaterial,
    pulseTimer: 0,
    pulseColor: 0x16a34a,
    presenceProgress: initialMachinePresence,
  };
}

function buildAdminBrowserStation(pickables: THREE.Object3D[]): {
  group: THREE.Group;
  screenMaterial: THREE.MeshStandardMaterial;
  haloMesh: THREE.Mesh;
  anchorWorld: THREE.Vector3;
  labelWorld: THREE.Vector3;
} {
  const position = SPECIAL_NODES.adminBrowser.position;
  const group = new THREE.Group();
  group.position.set(position[0], position[1], position[2]);
  group.rotation.y = 0.35;

  const baseMesh = new THREE.Mesh(
    createRoundedBoxGeometry(2.5, 0.22, 2.2, 0.24),
    createPlinthBaseMaterial(),
  );
  baseMesh.position.y = 0.12;
  baseMesh.castShadow = true;
  baseMesh.receiveShadow = true;
  baseMesh.userData = { kind: "special", identity: "admin-browser" };
  group.add(baseMesh);
  pickables.push(baseMesh);

  const aluminum = createAluminumMaterial();
  const deck = new THREE.Mesh(createRoundedBoxGeometry(1.56, 0.08, 1.08, 0.08), aluminum);
  deck.position.set(0, 0.3, 0.12);
  deck.castShadow = true;
  deck.userData = { kind: "special", identity: "admin-browser" };
  group.add(deck);
  pickables.push(deck);

  const lidGroup = new THREE.Group();
  lidGroup.position.set(0, 0.34, -0.38);
  lidGroup.rotation.x = -0.32;
  group.add(lidGroup);

  const lid = new THREE.Mesh(createRoundedBoxGeometry(1.56, 0.98, 0.07, 0.06), aluminum);
  lid.position.set(0, 0.5, 0);
  lid.castShadow = true;
  lidGroup.add(lid);

  const screenTexture = createLogoScreenTexture("./hogvaults-logo.png");
  const screenMaterial = new THREE.MeshStandardMaterial({
    map: screenTexture,
    color: 0xffffff,
    emissive: new THREE.Color(0xc27803),
    emissiveIntensity: 0.08,
    roughness: 0.22,
    metalness: 0.05,
  });

  const screen = new THREE.Mesh(new THREE.PlaneGeometry(1.42, 0.84), screenMaterial);
  screen.position.set(0, 0.5, 0.09);
  lidGroup.add(screen);

  const haloGeometry = new THREE.RingGeometry(1.36, 1.44, 48);
  const haloMaterial = new THREE.MeshBasicMaterial({
    color: 0xc27803,
    side: THREE.DoubleSide,
    transparent: true,
    opacity: 0.42,
  });

  const haloMesh = new THREE.Mesh(haloGeometry, haloMaterial);
  haloMesh.rotation.x = -Math.PI / 2;
  haloMesh.position.y = 0.03;
  group.add(haloMesh);

  return {
    group,
    screenMaterial,
    haloMesh,
    anchorWorld: new THREE.Vector3(position[0], 0.95, position[2]),
    labelWorld: new THREE.Vector3(position[0], 2.2, position[2]),
  };
}

function createLogoScreenTexture(imageUrl: string): THREE.CanvasTexture {
  const canvas = document.createElement("canvas");
  canvas.width = 1024;
  canvas.height = 608;
  const ctx = canvas.getContext("2d")!;

  ctx.fillStyle = "#fbfaf7";
  ctx.fillRect(0, 0, canvas.width, canvas.height);

  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.anisotropy = 8;

  const image = new Image();
  image.onload = () => {
    ctx.fillStyle = "#fbfaf7";
    ctx.fillRect(0, 0, canvas.width, canvas.height);

    const maxWidth = canvas.width * 0.82;
    const maxHeight = canvas.height * 0.56;
    const scale = Math.min(maxWidth / image.width, maxHeight / image.height);
    const drawWidth = image.width * scale;
    const drawHeight = image.height * scale;
    const drawX = (canvas.width - drawWidth) / 2;
    const drawY = (canvas.height - drawHeight) / 2;

    ctx.drawImage(image, drawX, drawY, drawWidth, drawHeight);
    texture.needsUpdate = true;
  };
  image.src = imageUrl;

  return texture;
}

function createWatermarkTexture(imageUrl: string): THREE.CanvasTexture {
  const canvas = document.createElement("canvas");
  canvas.width = 1024;
  canvas.height = 768;
  const ctx = canvas.getContext("2d")!;

  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;

  const image = new Image();
  image.onload = () => {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
    // Turn white background transparent so only the dark Vaultemort mark prints onto the table
    const imgData = ctx.getImageData(0, 0, canvas.width, canvas.height);
    const pixels = imgData.data;
    for (let index = 0; index < pixels.length; index += 4) {
      const brightness = (pixels[index] + pixels[index + 1] + pixels[index + 2]) / 3;
      if (brightness > 210) {
        pixels[index + 3] = 0;
      }
    }

    ctx.putImageData(imgData, 0, 0);
    texture.needsUpdate = true;
  };
  image.src = imageUrl;

  return texture;
}

function buildMeshArcs(anchors: Map<IdentityId, THREE.Vector3>): MeshArcVisual[] {
  const arcs: MeshArcVisual[] = [];

  for (const link of MESH_LINKS) {
    const arc = buildSingleMeshArc(anchors, link);
    if (arc) {
      arcs.push(arc);
    }
  }

  return arcs;
}

function buildSingleMeshArc(
  anchors: Map<IdentityId, THREE.Vector3>,
  link: MeshLink,
): MeshArcVisual | null {
  const start = anchors.get(link.from);
  const end = anchors.get(link.to);
  if (!start || !end) {
    return null;
  }

  const mid = start.clone().add(end).multiplyScalar(0.5);
  const distance = start.distanceTo(end);
  if (link.kind === "trust-anchor") {
    mid.y += 0.55;
  } else {
    mid.y += Math.min(2.6, 0.9 + distance * 0.16);
  }

  const curve = new THREE.QuadraticBezierCurve3(start, mid, end);
  const style = ARC_STYLES[link.kind];
  const geometry = new THREE.TubeGeometry(curve, 40, style.radius, 8, false);

  const material = new THREE.MeshStandardMaterial({
    color: style.color,
    roughness: 0.45,
    metalness: 0.25,
    transparent: true,
    opacity: style.opacity,
  });

  const mesh = new THREE.Mesh(geometry, material);
  return { link, curve, mesh, material };
}
