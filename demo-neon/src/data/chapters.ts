import type { AppId, IdentityId } from "./topology";

export type ChapterAction =
  | { id: "rotate-target"; label: string; targetApp: Exclude<AppId, "hogvaults"> }
  | { id: "toggle-laptop"; label: string }
  | { id: "replay-deploy"; label: string }
  | { id: "replay-outage"; label: string };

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
    tag: "01 / 08 · One App, Two Machines",
    comment:
      "Each machine keeps its own locked copy of the vault and unlocks only the secrets under /ec-mos-jp-gift-app/.",
    cameraPosition: [0.2, 7.6, 10.6],
    cameraTarget: [0.2, 0.3, 3.4],
    defaultXrayIdentity: null,
    action: null,
  },
  {
    index: 1,
    shortTitle: "Scale Up",
    tag: "02 / 08 · Adding a Machine",
    comment:
      "When a 3rd machine starts up, it automatically copies the locked vault from its neighbors and starts running.",
    cameraPosition: [0.2, 7.6, 10.6],
    cameraTarget: [0.2, 0.3, 3.4],
    defaultXrayIdentity: null,
    action: null,
  },
  {
    index: 2,
    shortTitle: "More Apps",
    tag: "03 / 08 · Growing the Fleet",
    comment:
      "Other Fly.io apps join the same network — hover any app to see which secret paths it can unlock.",
    cameraPosition: [2.8, 13.4, 15.0],
    cameraTarget: [2.6, 0, -0.8],
    defaultXrayIdentity: null,
    action: null,
  },
  {
    index: 3,
    shortTitle: "Change",
    tag: "04 / 08 · Updating via Hogvaults",
    comment:
      "An admin updates a secret on their laptop with Hogvaults, and only the app that uses that secret restarts.",
    cameraPosition: [-1.2, 12.6, 15.2],
    cameraTarget: [-0.8, 0.2, 0.4],
    defaultXrayIdentity: null,
    action: { id: "rotate-target", label: "Update rnr-uriwake Instead", targetApp: "rnr-uriwake" },
  },
  {
    index: 4,
    shortTitle: "No Laptop",
    tag: "05 / 08 · Admin Laptop Not Needed",
    comment:
      "Once the update is sent, the admin laptop can close — the apps stay online and keep syncing directly.",
    cameraPosition: [2.4, 13.4, 15.0],
    cameraTarget: [2.0, 0, -0.6],
    defaultXrayIdentity: null,
    action: { id: "toggle-laptop", label: "Open Admin Laptop" },
  },
  {
    index: 5,
    shortTitle: "Deploy",
    tag: "06 / 08 · App Deployment",
    comment:
      "When a deployment replaces an app's machines, the brand-new machines automatically receive the latest locked vault from peers.",
    cameraPosition: [1.4, 10.4, 13.6],
    cameraTarget: [1.4, 0.2, 1.4],
    defaultXrayIdentity: null,
    action: { id: "replay-deploy", label: "Replay Deployment" },
  },
  {
    index: 6,
    shortTitle: "Mesh Dead",
    tag: "07 / 08 · If All Apps Go Offline",
    comment:
      "If apps shut down one by one until none remain, the mesh has no peer left online to share the vault.",
    cameraPosition: [2.4, 13.6, 15.2],
    cameraTarget: [2.0, 0, -0.8],
    defaultXrayIdentity: null,
    action: { id: "replay-outage", label: "Replay Outage" },
  },
  {
    index: 7,
    shortTitle: "Backup",
    tag: "08 / 08 · Periodic Backup Node",
    comment:
      "A hogvaults backup server connects, fetches and stores the locked vault without reading any secret, then disconnects on a repeating cycle.",
    cameraPosition: [-1.2, 14.4, 16.4],
    cameraTarget: [-0.8, 0, -0.8],
    defaultXrayIdentity: null,
    action: null,
  },
];
