import type { IdentityId } from "./topology";

export type Locale = "en" | "ja";

type ChapterCopy = {
  shortTitle: string;
  comment: string;
};

type LocaleStrings = {
  langSwitch: string;
  adminLaptopName: string;
  adminLaptopMeta: string;
  adminLaptopBadge: string;
  canRead: string;
  locked: string;
  readsZero: string;
  readsCount: (readable: number, total: number) => string;
  hoverAdminSub: string;
  hoverBackupSub: string;
  hoverAppSub: (identity: IdentityId) => string;
  machineCount: (count: number) => string;
  replacingMachines: string;
  deploying: string;
  offline: string;
  fetchingVault: string;
  waitingVault: string;
  machineDead: (count: number) => string;
  restartingKey: string;
  checkingUpdate: string;
  unchangedRunning: string;
  storedCannotRead: string;
  readsSecrets: (count: number) => string;
  topbarStats: (version: number, apps: number, machines: number) => string;
  actionUpdateRnr: string;
  actionOpenLaptop: string;
  actionCloseLaptop: string;
  actionReplayDeploy: string;
  actionReplayOutage: string;
  actionReplayAlert: string;
  actionPlaygroundChange: string;
  actionConnectLaptop: string;
  actionPlaygroundAddApp: string;
  actionAllAppsAdded: string;
  menuRedeploy: string;
  menuKillAlert: string;
  menuRemoveApp: string;
  menuDisconnectLaptop: string;
  slackTitle: string;
  slackBody: string;
  chapters: ChapterCopy[];
};

const TRANSLATIONS: Record<Locale, LocaleStrings> = {
  en: {
    langSwitch: "日本語",
    adminLaptopName: "Admin Laptop",
    adminLaptopMeta: "Hogvaults App · Locks locally",
    adminLaptopBadge: "Reads all 8",
    canRead: "CAN READ",
    locked: "LOCKED",
    readsZero: "Reads 0 / 8",
    readsCount: (readable, total) => `Reads ${readable} / ${total}`,
    hoverAdminSub: "Encrypts & unlocks all paths locally on laptop",
    hoverBackupSub: "Stores locked vault 24/7 — cannot read any path",
    hoverAppSub: (identity) => `Only unlocks paths under /${identity}/`,
    machineCount: (count) => {
      if (count === 1) {
        return "1 machine";
      }
      return `${count} machines`;
    },
    replacingMachines: "Replacing machines…",
    deploying: "Deploying",
    offline: "Offline",
    fetchingVault: "Fetching locked vault…",
    waitingVault: "Waiting for vault…",
    machineDead: (count) => `${count} machine dead`,
    restartingKey: "Restarting with new key",
    checkingUpdate: "Checking update…",
    unchangedRunning: "Unchanged · Still running",
    storedCannotRead: "Stored · Cannot read secrets",
    readsSecrets: (count) => `Reads ${count} secrets`,
    topbarStats: (version, apps, machines) => {
      let appWord = "Apps";
      if (apps === 1) {
        appWord = "App";
      }
      let machineWord = "Machines";
      if (machines === 1) {
        machineWord = "Machine";
      }
      return `Vault v${version} · ${apps} Online ${appWord} · ${machines} ${machineWord}`;
    },
    actionUpdateRnr: "Update rnr-uriwake",
    actionOpenLaptop: "Open Admin Laptop",
    actionCloseLaptop: "Close Admin Laptop",
    actionReplayDeploy: "Replay Deploy",
    actionReplayOutage: "Replay Outage",
    actionReplayAlert: "Replay Machine Failure",
    actionPlaygroundChange: "Change via Laptop",
    actionConnectLaptop: "Connect Laptop",
    actionPlaygroundAddApp: "Add Random App",
    actionAllAppsAdded: "All Apps Active",
    menuRedeploy: "Redeploy",
    menuKillAlert: "Kill Machine (Alert)",
    menuRemoveApp: "Remove App",
    menuDisconnectLaptop: "Disconnect Laptop",
    slackTitle: "Machine failure detected",
    slackBody: "The machine was reported unreachable.",
    chapters: [
      {
        shortTitle: "First App",
        comment: "ec-mos-jp-gift-app starts with 2 machines and its own locked secrets.",
      },
      {
        shortTitle: "Scale Up",
        comment: "A 3rd machine joins and copies the locked vault from its neighbors.",
      },
      {
        shortTitle: "More Apps",
        comment: "Other apps join the mesh — hover any app to see what it can read.",
      },
      {
        shortTitle: "Change",
        comment: "Admin updates a secret in Hogvaults; only the affected app restarts.",
      },
      {
        shortTitle: "No Laptop",
        comment: "Admin laptop closes — apps stay online and keep syncing directly.",
      },
      {
        shortTitle: "Deploy",
        comment: "Deploying replaces machines; peers send them the latest vault.",
      },
      {
        shortTitle: "Mesh Dead",
        comment: "If every app shuts down, no peer is left and the mesh dies.",
      },
      {
        shortTitle: "Backup",
        comment: "One hogvaults backup node periodically saves the locked vault (reads 0 secrets).",
      },
      {
        shortTitle: "Alerts",
        comment: "When a machine dies, peers check it and alert Slack — no monitoring server needed.",
      },
      {
        shortTitle: "Playground",
        comment: "Click any app to redeploy, trigger a failure alert, or remove it — or use the buttons.",
      },
    ],
  },
  ja: {
    langSwitch: "EN",
    adminLaptopName: "管理用PC",
    adminLaptopMeta: "Hogvaults アプリ・端末内で暗号化",
    adminLaptopBadge: "全 8 件を閲覧可能",
    canRead: "閲覧可能",
    locked: "ロック中",
    readsZero: "0 / 8 件（閲覧不可）",
    readsCount: (readable, total) => `${readable} / ${total} 件を閲覧`,
    hoverAdminSub: "管理用PC内で全パスを暗号化・復号",
    hoverBackupSub: "暗号化 Vault を保持（中身は一切閲覧不可）",
    hoverAppSub: (identity) => `/${identity}/ 配下のパスのみ復号可能`,
    machineCount: (count) => `${count} 台`,
    replacingMachines: "マシン入替中…",
    deploying: "デプロイ中",
    offline: "オフライン",
    fetchingVault: "暗号化 Vault を取得中…",
    waitingVault: "Vault を待機中…",
    machineDead: (count) => `${count} 台ダウン`,
    restartingKey: "新しい鍵で再起動中",
    checkingUpdate: "更新を確認中…",
    unchangedRunning: "変更なし・稼働継続",
    storedCannotRead: "保存済み・秘密情報は閲覧不可",
    readsSecrets: (count) => `秘密情報 ${count} 件を閲覧`,
    topbarStats: (version, apps, machines) =>
      `Vault v${version} · 稼働中 ${apps} アプリ · ${machines} 台`,
    actionUpdateRnr: "rnr-uriwake を更新",
    actionOpenLaptop: "管理用PCを開く",
    actionCloseLaptop: "管理用PCを閉じる",
    actionReplayDeploy: "デプロイを再生",
    actionReplayOutage: "障害を再生",
    actionReplayAlert: "マシン障害を再生",
    actionPlaygroundChange: "管理用PCで更新",
    actionConnectLaptop: "管理用PCを接続",
    actionPlaygroundAddApp: "アプリを追加",
    actionAllAppsAdded: "全アプリ稼働中",
    menuRedeploy: "再デプロイ",
    menuKillAlert: "マシン停止（アラート）",
    menuRemoveApp: "アプリを削除",
    menuDisconnectLaptop: "管理用PCを切断",
    slackTitle: "マシン障害を検知",
    slackBody: "マシンへの到達不能が報告されました。",
    chapters: [
      {
        shortTitle: "最初のアプリ",
        comment: "ec-mos-jp-gift-app が2台のマシンと自アプリ専用の暗号化秘密情報で稼働します。",
      },
      {
        shortTitle: "スケール",
        comment: "3台目のマシンが追加されると、隣のマシンから暗号化 Vault を自動で同期します。",
      },
      {
        shortTitle: "アプリ追加",
        comment: "他のアプリもメッシュに参加します。カーソルを合わせると閲覧可能なパスが確認できます。",
      },
      {
        shortTitle: "秘密情報の更新",
        comment: "管理者が Hogvaults で秘密情報を更新すると、影響を受けるアプリだけが再起動します。",
      },
      {
        shortTitle: "PC不要",
        comment: "管理用PCを閉じても、アプリ同士が直接同期しながら稼働を続けます。",
      },
      {
        shortTitle: "デプロイ",
        comment: "デプロイでマシンが入れ替わっても、他ピアから最新の暗号化 Vault が自動で届きます。",
      },
      {
        shortTitle: "メッシュ停止",
        comment: "すべてのアプリが同時に停止すると、Vault を共有できるピアがいなくなります。",
      },
      {
        shortTitle: "バックアップ",
        comment: "1台の hogvaults バックアップが定期的に暗号化 Vault を保存します（中身は閲覧不可）。",
      },
      {
        shortTitle: "アラート",
        comment: "マシンが停止すると周囲のピアが確認して Slack に通知するため、専用の監視サーバーは不要です。",
      },
      {
        shortTitle: "自由操作",
        comment: "アプリをクリックして再デプロイ・障害通知・削除、またはボタンから更新やアプリ追加を試せます。",
      },
    ],
  },
};

export function t(locale: Locale): LocaleStrings {
  return TRANSLATIONS[locale];
}

export function getLocalizedIdentityName(identity: IdentityId, locale: Locale): string {
  if (identity === "admin-browser") {
    return TRANSLATIONS[locale].adminLaptopName;
  }

  return identity;
}
