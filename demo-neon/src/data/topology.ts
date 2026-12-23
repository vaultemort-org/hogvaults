export type AppId =
  | "hogvaults"
  | "ec-mos-jp-gift-app"
  | "rnr-uriwake"
  | "prosusshop-jp-app"
  | "angelux-app";

export type IdentityId = "root" | "admin-browser" | AppId;

export type MachineStatus =
  | "running"
  | "booting"
  | "verifying"
  | "restarting"
  | "unchanged"
  | "offline"
  | "revoked";

export type FlyMachine = {
  id: string;
  appId: AppId;
  region: string;
  endpointId: string;
  offsetX: number;
  offsetZ: number;
  active: boolean;
  status: MachineStatus;
  vaultVersion: number;
  restartCount: number;
  lastEvent: string;
};

export type FlyApp = {
  id: AppId;
  name: string;
  roleLabel: string;
  summary: string;
  grantedPrefix: string | null;
  accentHex: string;
  position: [number, number, number];
  plinthSize: [number, number];
  active: boolean;
  machines: FlyMachine[];
};

export type VaultSecret = {
  path: string;
  appId: Exclude<AppId, "hogvaults">;
  envName: string;
  sampleValue: string;
  rotatedValue: string;
  isRotated: boolean;
  description: string;
};

export type MeshLink = {
  from: IdentityId;
  to: IdentityId;
  kind: "p2p" | "wasm-p2p" | "trust-anchor";
};

export const SPECIAL_NODES = {
  adminBrowser: {
    id: "admin-browser" as const,
    name: "Admin Laptop (Hogvaults)",
    roleLabel: "Encrypts & signs locally",
    endpointId: "8f3a91c4...e2b7d104",
    position: [-8.6, 0, 0.2] as [number, number, number],
    accentHex: "#c27803",
  },
  offlineRoot: {
    id: "root" as const,
    name: "Root Trust Key",
    roleLabel: "Kept offline",
    endpointId: "1a0c44fe...99d0a712",
    position: [-9.2, 0, -4.4] as [number, number, number],
    accentHex: "#6b5b47",
  },
};

export function createInitialApps(): FlyApp[] {
  return [
    {
      id: "hogvaults",
      name: "hogvaults",
      roleLabel: "Persistent Nodes · 0 Secrets Readable",
      summary:
        "Serves the Hogvaults web app and keeps always-on encrypted vault copies so the mesh stays online 24/7 — without ever holding a decryption key.",
      grantedPrefix: null,
      accentHex: "#475569",
      position: [-4.9, 0, -2.1],
      plinthSize: [3.2, 2.3],
      active: false,
      machines: [
        {
          id: "hogvaults-nrt-1",
          appId: "hogvaults",
          region: "nrt",
          endpointId: "3d8e12a0...7c41f902",
          offsetX: -0.78,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "Replicating encrypted vaultemort.json",
        },
        {
          id: "hogvaults-nrt-2",
          appId: "hogvaults",
          region: "nrt",
          endpointId: "5b19c7e2...11a8d430",
          offsetX: 0.78,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "Replicating encrypted vaultemort.json",
        },
      ],
    },
    {
      id: "ec-mos-jp-gift-app",
      name: "ec-mos-jp-gift-app",
      roleLabel: "Gift Storefront · /ec-mos-jp-gift-app/",
      summary:
        "Three Tokyo machines supervised by vaultemort. Can decrypt only gift-storefront secrets and automatically restarts if those keys change.",
      grantedPrefix: "/ec-mos-jp-gift-app/",
      accentHex: "#15803d",
      position: [0.2, 0, 3.8],
      plinthSize: [4.5, 2.3],
      active: true,
      machines: [
        {
          id: "ec-mos-nrt-a",
          appId: "ec-mos-jp-gift-app",
          region: "nrt",
          endpointId: "a41f09b1...6e32c811",
          offsetX: -1.42,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /ec-mos-jp-gift-app/",
        },
        {
          id: "ec-mos-nrt-b",
          appId: "ec-mos-jp-gift-app",
          region: "nrt",
          endpointId: "b72e41d9...9f04a520",
          offsetX: 0,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /ec-mos-jp-gift-app/",
        },
        {
          id: "ec-mos-nrt-c",
          appId: "ec-mos-jp-gift-app",
          region: "nrt",
          endpointId: "c904a8f3...2b17e644",
          offsetX: 1.42,
          offsetZ: 0,
          active: false,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /ec-mos-jp-gift-app/",
        },
      ],
    },
    {
      id: "rnr-uriwake",
      name: "rnr-uriwake",
      roleLabel: "Order Routing · /rnr-uriwake/",
      summary:
        "Two machines handling order sorting. Receives the same signed vault file as everyone else, yet can open only /rnr-uriwake/* secrets.",
      grantedPrefix: "/rnr-uriwake/",
      accentHex: "#1d4ed8",
      position: [6.2, 0, 1.5],
      plinthSize: [3.2, 2.3],
      active: false,
      machines: [
        {
          id: "rnr-nrt-a",
          appId: "rnr-uriwake",
          region: "nrt",
          endpointId: "d18c77a2...83e0b199",
          offsetX: -0.78,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /rnr-uriwake/",
        },
        {
          id: "rnr-nrt-b",
          appId: "rnr-uriwake",
          region: "nrt",
          endpointId: "e65a20c8...41f9d307",
          offsetX: 0.78,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /rnr-uriwake/",
        },
      ],
    },
    {
      id: "prosusshop-jp-app",
      name: "prosusshop-jp-app",
      roleLabel: "Commerce Engine · /prosusshop-jp-app/",
      summary:
        "Three machines powering Japan storefront operations. Shares encrypted vault blobs peer-to-peer while keeping its own payment keys isolated.",
      grantedPrefix: "/prosusshop-jp-app/",
      accentHex: "#b45309",
      position: [5.4, 0, -4.1],
      plinthSize: [4.5, 2.3],
      active: false,
      machines: [
        {
          id: "prosus-nrt-a",
          appId: "prosusshop-jp-app",
          region: "nrt",
          endpointId: "f02b91e4...55c1a872",
          offsetX: -1.42,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /prosusshop-jp-app/",
        },
        {
          id: "prosus-nrt-b",
          appId: "prosusshop-jp-app",
          region: "nrt",
          endpointId: "14d7c3f0...92b8e015",
          offsetX: 0,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /prosusshop-jp-app/",
        },
        {
          id: "prosus-hnd-c",
          appId: "prosusshop-jp-app",
          region: "hnd",
          endpointId: "28e1a6b7...60d4f931",
          offsetX: 1.42,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /prosusshop-jp-app/",
        },
      ],
    },
    {
      id: "angelux-app",
      name: "angelux-app",
      roleLabel: "Clinic Platform · /angelux-app/",
      summary:
        "Two machines serving booking and clinic services. Completely isolated from commerce secrets even though every machine syncs on one mesh.",
      grantedPrefix: "/angelux-app/",
      accentHex: "#9d174d",
      position: [-0.3, 0, -5.2],
      plinthSize: [3.2, 2.3],
      active: false,
      machines: [
        {
          id: "angelux-nrt-a",
          appId: "angelux-app",
          region: "nrt",
          endpointId: "73c9f2a1...08e5b416",
          offsetX: -0.78,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /angelux-app/",
        },
        {
          id: "angelux-nrt-b",
          appId: "angelux-app",
          region: "nrt",
          endpointId: "91a0d5c3...47f2e809",
          offsetX: 0.78,
          offsetZ: 0,
          active: true,
          status: "running",
          vaultVersion: 42,
          restartCount: 0,
          lastEvent: "vaultemort run watching /angelux-app/",
        },
      ],
    },
  ];
}

export function createInitialSecrets(): VaultSecret[] {
  return [
    {
      path: "/ec-mos-jp-gift-app/STRIPE_KEY",
      appId: "ec-mos-jp-gift-app",
      envName: "STRIPE_KEY",
      sampleValue: "sk_live_mos_94f2…a81c",
      rotatedValue: "sk_live_mos_77e9…d40b",
      isRotated: false,
      description: "Live gift-card checkout key",
    },
    {
      path: "/ec-mos-jp-gift-app/GIFT_DB_URL",
      appId: "ec-mos-jp-gift-app",
      envName: "GIFT_DB_URL",
      sampleValue: "postgres://gift_rw@nrt.internal/mos",
      rotatedValue: "postgres://gift_v2@nrt.internal/mos",
      isRotated: false,
      description: "Primary gift order database",
    },
    {
      path: "/rnr-uriwake/ROUTING_API_KEY",
      appId: "rnr-uriwake",
      envName: "ROUTING_API_KEY",
      sampleValue: "rnr_live_51c0…9e2a",
      rotatedValue: "rnr_live_88b4…1f7c",
      isRotated: false,
      description: "Warehouse dispatch API token",
    },
    {
      path: "/rnr-uriwake/URIWAKE_DB_PASS",
      appId: "rnr-uriwake",
      envName: "URIWAKE_DB_PASS",
      sampleValue: "uw_90a4…f211",
      rotatedValue: "uw_62d8…c903",
      isRotated: false,
      description: "Order sorting database password",
    },
    {
      path: "/prosusshop-jp-app/SHOP_PAYMENT_KEY",
      appId: "prosusshop-jp-app",
      envName: "SHOP_PAYMENT_KEY",
      sampleValue: "ps_live_38d1…7b0e",
      rotatedValue: "ps_live_99a2…4e5d",
      isRotated: false,
      description: "Storefront payment processor key",
    },
    {
      path: "/prosusshop-jp-app/INVENTORY_TOKEN",
      appId: "prosusshop-jp-app",
      envName: "INVENTORY_TOKEN",
      sampleValue: "inv_tok_44e2…09ac",
      rotatedValue: "inv_tok_71f0…33bd",
      isRotated: false,
      description: "Real-time stock sync credential",
    },
    {
      path: "/angelux-app/CLINIC_DB_URL",
      appId: "angelux-app",
      envName: "CLINIC_DB_URL",
      sampleValue: "postgres://clinic_rw@nrt.internal/angelux",
      rotatedValue: "postgres://clinic_v2@nrt.internal/angelux",
      isRotated: false,
      description: "Patient & reservation database",
    },
    {
      path: "/angelux-app/BOOKING_WEBHOOK_SECRET",
      appId: "angelux-app",
      envName: "BOOKING_WEBHOOK_SECRET",
      sampleValue: "whsec_ang_29b7…61ef",
      rotatedValue: "whsec_ang_84c1…90da",
      isRotated: false,
      description: "Signed booking notification key",
    },
  ];
}

export const MESH_LINKS: MeshLink[] = [
  { from: "admin-browser", to: "hogvaults", kind: "wasm-p2p" },
  { from: "admin-browser", to: "ec-mos-jp-gift-app", kind: "wasm-p2p" },
  // Decentralised peer-to-peer mesh across Fly.io apps (no single hub)
  { from: "hogvaults", to: "ec-mos-jp-gift-app", kind: "p2p" },
  { from: "hogvaults", to: "angelux-app", kind: "p2p" },
  { from: "ec-mos-jp-gift-app", to: "rnr-uriwake", kind: "p2p" },
  { from: "ec-mos-jp-gift-app", to: "angelux-app", kind: "p2p" },
  { from: "rnr-uriwake", to: "prosusshop-jp-app", kind: "p2p" },
  { from: "prosusshop-jp-app", to: "angelux-app", kind: "p2p" },
  { from: "hogvaults", to: "prosusshop-jp-app", kind: "p2p" },
  { from: "rnr-uriwake", to: "angelux-app", kind: "p2p" },
];

export function canIdentityReadSecret(
  identity: IdentityId,
  secret: VaultSecret,
  machineRevoked = false,
): boolean {
  if (identity === "root" || identity === "admin-browser") {
    return true;
  }

  if (identity === "hogvaults") {
    return false;
  }

  if (machineRevoked) {
    return false;
  }

  return identity === secret.appId;
}

export function getIdentityDisplayName(identity: IdentityId): string {
  if (identity === "root") {
    return "Root Trust Key";
  }

  if (identity === "admin-browser") {
    return "Admin Laptop (Hogvaults)";
  }

  return identity;
}
