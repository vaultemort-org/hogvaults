import type { AppId, IdentityId } from "./topology";

export type ChapterAction =
  | { id: "rotate-target"; targetApp: Exclude<AppId, "hogvaults"> }
  | { id: "toggle-laptop" }
  | { id: "replay-deploy" }
  | { id: "replay-outage" }
  | { id: "replay-alert" }
  | { id: "playground-change" }
  | { id: "playground-add-app" };

export type ChapterDefinition = {
  index: number;
  tag: string;
  cameraPosition: [number, number, number];
  cameraTarget: [number, number, number];
  defaultXrayIdentity: IdentityId | null;
  actions: ChapterAction[];
};

export const CHAPTERS: ChapterDefinition[] = [
  {
    index: 0,
    tag: "01 / 10",
    cameraPosition: [0.2, 7.6, 10.6],
    cameraTarget: [0.2, 0.3, 3.4],
    defaultXrayIdentity: null,
    actions: [],
  },
  {
    index: 1,
    tag: "02 / 10",
    cameraPosition: [0.2, 7.6, 10.6],
    cameraTarget: [0.2, 0.3, 3.4],
    defaultXrayIdentity: null,
    actions: [],
  },
  {
    index: 2,
    tag: "03 / 10",
    cameraPosition: [2.8, 13.4, 15.0],
    cameraTarget: [2.6, 0, -0.8],
    defaultXrayIdentity: null,
    actions: [],
  },
  {
    index: 3,
    tag: "04 / 10",
    cameraPosition: [-1.2, 12.6, 15.2],
    cameraTarget: [-0.8, 0.2, 0.4],
    defaultXrayIdentity: null,
    actions: [{ id: "rotate-target", targetApp: "rnr-uriwake" }],
  },
  {
    index: 4,
    tag: "05 / 10",
    cameraPosition: [2.4, 13.4, 15.0],
    cameraTarget: [2.0, 0, -0.6],
    defaultXrayIdentity: null,
    actions: [{ id: "toggle-laptop" }],
  },
  {
    index: 5,
    tag: "06 / 10",
    cameraPosition: [1.4, 10.4, 13.6],
    cameraTarget: [1.4, 0.2, 1.4],
    defaultXrayIdentity: null,
    actions: [{ id: "replay-deploy" }],
  },
  {
    index: 6,
    tag: "07 / 10",
    cameraPosition: [2.4, 13.6, 15.2],
    cameraTarget: [2.0, 0, -0.8],
    defaultXrayIdentity: null,
    actions: [{ id: "replay-outage" }],
  },
  {
    index: 7,
    tag: "08 / 10",
    cameraPosition: [-1.2, 14.4, 16.4],
    cameraTarget: [-0.8, 0, -0.8],
    defaultXrayIdentity: null,
    actions: [],
  },
  {
    index: 8,
    tag: "09 / 10",
    cameraPosition: [3.2, 11.4, 13.8],
    cameraTarget: [2.8, 0.2, 0.4],
    defaultXrayIdentity: null,
    actions: [{ id: "replay-alert" }],
  },
  {
    index: 9,
    tag: "10 / 10",
    cameraPosition: [-1.2, 14.4, 16.4],
    cameraTarget: [-0.8, 0, -0.8],
    defaultXrayIdentity: null,
    actions: [{ id: "playground-change" }, { id: "playground-add-app" }],
  },
];
