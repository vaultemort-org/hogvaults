import type { AppId, IdentityId } from "./topology";

export type ChapterAction =
  | { id: "rotate-target"; label: string; targetApp: Exclude<AppId, "hogvaults"> }
  | { id: "toggle-laptop"; label: string }
  | { id: "replay-deploy"; label: string }
  | { id: "replay-outage"; label: string }
  | { id: "replay-alert"; label: string };

export type ChapterDefinition = {
  index: number;
  shortTitle: string;
  tag: string;
  comment: string;
  cameraPosition: [number, number, number];
  cameraTarget: [number, number, number];
  defaultXrayIdentity: IdentityId | null;
  action: ChapterAction | null;
};

export const CHAPTERS: ChapterDefinition[] = [
  {
    index: 0,
    shortTitle: "First App",
    tag: "01 / 09",
    comment: "ec-mos-jp-gift-app starts with 2 machines and its own locked secrets.",
    cameraPosition: [0.2, 7.6, 10.6],
    cameraTarget: [0.2, 0.3, 3.4],
    defaultXrayIdentity: null,
    action: null,
  },
  {
    index: 1,
    shortTitle: "Scale Up",
    tag: "02 / 09",
    comment: "A 3rd machine joins and copies the locked vault from its neighbors.",
    cameraPosition: [0.2, 7.6, 10.6],
    cameraTarget: [0.2, 0.3, 3.4],
    defaultXrayIdentity: null,
    action: null,
  },
  {
    index: 2,
    shortTitle: "More Apps",
    tag: "03 / 09",
    comment: "Other apps join the mesh — hover any app to see what it can read.",
    cameraPosition: [2.8, 13.4, 15.0],
    cameraTarget: [2.6, 0, -0.8],
    defaultXrayIdentity: null,
    action: null,
  },
  {
    index: 3,
    shortTitle: "Change",
    tag: "04 / 09",
    comment: "Admin updates a secret in Hogvaults; only the affected app restarts.",
    cameraPosition: [-1.2, 12.6, 15.2],
    cameraTarget: [-0.8, 0.2, 0.4],
    defaultXrayIdentity: null,
    action: { id: "rotate-target", label: "Update rnr-uriwake", targetApp: "rnr-uriwake" },
  },
  {
    index: 4,
    shortTitle: "No Laptop",
    tag: "05 / 09",
    comment: "Admin laptop closes — apps stay online and keep syncing directly.",
    cameraPosition: [2.4, 13.4, 15.0],
    cameraTarget: [2.0, 0, -0.6],
    defaultXrayIdentity: null,
    action: { id: "toggle-laptop", label: "Open Admin Laptop" },
  },
  {
    index: 5,
    shortTitle: "Deploy",
    tag: "06 / 09",
    comment: "Deploying replaces machines; peers send them the latest vault.",
    cameraPosition: [1.4, 10.4, 13.6],
    cameraTarget: [1.4, 0.2, 1.4],
    defaultXrayIdentity: null,
    action: { id: "replay-deploy", label: "Replay Deploy" },
  },
  {
    index: 6,
    shortTitle: "Mesh Dead",
    tag: "07 / 09",
    comment: "If every app shuts down, no peer is left and the mesh dies.",
    cameraPosition: [2.4, 13.6, 15.2],
    cameraTarget: [2.0, 0, -0.8],
    defaultXrayIdentity: null,
    action: { id: "replay-outage", label: "Replay Outage" },
  },
  {
    index: 7,
    shortTitle: "Backup",
    tag: "08 / 09",
    comment: "One hogvaults backup node periodically saves the locked vault (reads 0 secrets).",
    cameraPosition: [-1.2, 14.4, 16.4],
    cameraTarget: [-0.8, 0, -0.8],
    defaultXrayIdentity: null,
    action: null,
  },
  {
    index: 8,
    shortTitle: "Alerts",
    tag: "09 / 09",
    comment: "When a machine dies, peers alert Slack directly — no separate monitoring server needed.",
    cameraPosition: [3.2, 11.4, 13.8],
    cameraTarget: [2.8, 0.2, 0.4],
    defaultXrayIdentity: null,
    action: { id: "replay-alert", label: "Replay Machine Failure" },
  },
];
