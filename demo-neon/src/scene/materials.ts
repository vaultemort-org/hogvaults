import * as THREE from "three";
import type { MachineStatus } from "../data/topology";

export const STUDIO_BG = 0xf3f1ec;
export const TABLE_COLOR = 0xe9e6de;

const VAULT_VERSION_PALETTE = [
  "#0f766e", // v42: deep teal
  "#d97706", // v43: warm amber
  "#2563eb", // v44: cobalt blue
  "#be185d", // v45: rosewood plum
  "#15803d", // v46: forest emerald
];

export function vaultVersionToHex(version: number): string {
  const offset = Math.max(0, version - 42);
  return VAULT_VERSION_PALETTE[offset % VAULT_VERSION_PALETTE.length];
}

export function vaultVersionToNumber(version: number): number {
  return Number.parseInt(vaultVersionToHex(version).replace("#", ""), 16);
}

export function createPlinthBaseMaterial(): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: 0xfbfaf7,
    roughness: 0.72,
    metalness: 0.04,
  });
}

export function createPlinthTrayMaterial(): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: 0xdedad0,
    roughness: 0.82,
    metalness: 0.06,
  });
}

export function createAccentMaterial(hex: string): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: new THREE.Color(hex),
    roughness: 0.42,
    metalness: 0.12,
  });
}

export function createMachineChassisMaterial(): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: 0x262930,
    roughness: 0.36,
    metalness: 0.58,
  });
}

export function createMachineTopMaterial(): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: 0x343842,
    roughness: 0.44,
    metalness: 0.48,
  });
}

export function createGlassVaultMaterial(accentHex: string): THREE.MeshPhysicalMaterial {
  return new THREE.MeshPhysicalMaterial({
    color: new THREE.Color(accentHex),
    roughness: 0.16,
    metalness: 0.05,
    transmission: 0.55,
    thickness: 0.6,
    transparent: true,
    opacity: 0.88,
  });
}

export function createBrassMaterial(): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: 0xc28a2e,
    roughness: 0.28,
    metalness: 0.82,
  });
}

export function createAluminumMaterial(): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: 0xd9dde3,
    roughness: 0.3,
    metalness: 0.72,
  });
}

export function createStatusLedMaterial(colorHex: number): THREE.MeshStandardMaterial {
  return new THREE.MeshStandardMaterial({
    color: colorHex,
    emissive: new THREE.Color(colorHex),
    emissiveIntensity: 0.85,
    roughness: 0.2,
    metalness: 0.1,
  });
}

export function statusToLedColor(status: MachineStatus): number {
  if (status === "running" || status === "unchanged") {
    return 0x16a34a;
  }

  if (status === "booting") {
    return 0xe2e8f0;
  }

  if (status === "verifying") {
    return 0xd97706;
  }

  if (status === "restarting") {
    return 0xd94826;
  }

  if (status === "revoked") {
    return 0xbe123c;
  }

  return 0x94a3b8;
}
