import * as THREE from "three";
import type { IdentityId } from "../data/topology";
import type { DioramaScene } from "./diorama";

type ActivePacket = {
  mesh: THREE.Group;
  curve: THREE.QuadraticBezierCurve3;
  progress: number;
  speed: number;
  to: IdentityId;
  tampered: boolean;
  onArrive?: (to: IdentityId) => void;
};

export type PacketSystem = {
  group: THREE.Group;
  packets: ActivePacket[];
};

export function createPacketSystem(): PacketSystem {
  return {
    group: new THREE.Group(),
    packets: [],
  };
}

export function spawnPacket(
  system: PacketSystem,
  diorama: DioramaScene,
  from: IdentityId,
  to: IdentityId,
  options: {
    colorHex: number;
    tampered?: boolean;
    speed?: number;
    onArrive?: (to: IdentityId) => void;
  },
): void {
  const start = diorama.nodeAnchors.get(from)!;
  const end = diorama.nodeAnchors.get(to)!;

  const mid = start.clone().add(end).multiplyScalar(0.5);
  const distance = start.distanceTo(end);
  mid.y += Math.min(2.8, 1.0 + distance * 0.18);

  const curve = new THREE.QuadraticBezierCurve3(start.clone(), mid, end.clone());
  const tampered = options.tampered === true;
  const mesh = buildEnvelopeMesh(options.colorHex, tampered);
  mesh.position.copy(start);
  system.group.add(mesh);

  system.packets.push({
    mesh,
    curve,
    progress: 0,
    speed: options.speed ?? 0.82,
    to,
    tampered,
    onArrive: options.onArrive,
  });
}

export function updatePackets(system: PacketSystem, dt: number): void {
  for (let index = system.packets.length - 1; index >= 0; index -= 1) {
    const packet = system.packets[index];
    packet.progress += dt * packet.speed;

    if (packet.progress >= 1) {
      const callback = packet.onArrive;
      const target = packet.to;
      system.group.remove(packet.mesh);
      disposePacketGroup(packet.mesh);
      system.packets.splice(index, 1);

      if (callback) {
        callback(target);
      }

      continue;
    }

    const eased = easeInOutCubic(packet.progress);
    const point = packet.curve.getPoint(eased);
    packet.mesh.position.copy(point);

    let spinRate = 3.2;
    if (packet.tampered) {
      spinRate = 7.5;
    }

    packet.mesh.rotation.y += dt * spinRate;
    packet.mesh.rotation.x += dt * 1.6;
  }
}

// support
function buildEnvelopeMesh(colorHex: number, tampered: boolean): THREE.Group {
  const group = new THREE.Group();

  let coreGeometry: THREE.BufferGeometry = new THREE.BoxGeometry(0.32, 0.22, 0.24);
  let coreColor = colorHex;
  let ringColor = 0xd49b38;
  let ringEmissive = 0xc27803;

  if (tampered) {
    coreGeometry = new THREE.OctahedronGeometry(0.24, 0);
    coreColor = 0xdc2626;
    ringColor = 0xef4444;
    ringEmissive = 0xef4444;
  }

  const coreMaterial = new THREE.MeshStandardMaterial({
    color: coreColor,
    emissive: new THREE.Color(coreColor),
    emissiveIntensity: 0.45,
    roughness: 0.25,
    metalness: 0.2,
  });

  const core = new THREE.Mesh(coreGeometry, coreMaterial);
  group.add(core);

  const ringGeometry = new THREE.TorusGeometry(0.29, 0.032, 10, 24);
  const ringMaterial = new THREE.MeshStandardMaterial({
    color: ringColor,
    emissive: new THREE.Color(ringEmissive),
    emissiveIntensity: 0.5,
    roughness: 0.25,
    metalness: 0.7,
  });

  const ring = new THREE.Mesh(ringGeometry, ringMaterial);
  ring.rotation.x = Math.PI / 2;
  group.add(ring);

  return group;
}

function disposePacketGroup(group: THREE.Group): void {
  group.traverse((object) => {
    if (object instanceof THREE.Mesh) {
      object.geometry.dispose();
      if (Array.isArray(object.material)) {
        for (const material of object.material) {
          material.dispose();
        }
      } else {
        object.material.dispose();
      }
    }
  });
}

function easeInOutCubic(progress: number): number {
  if (progress < 0.5) {
    return 4 * progress * progress * progress;
  }

  return 1 - Math.pow(-2 * progress + 2, 3) / 2;
}
