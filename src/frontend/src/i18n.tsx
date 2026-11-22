import { createContext, useContext, useEffect, useState, type ReactNode } from "react";

type Language = "en" | "ja";

const japanese: Record<string, string> = {
  "Language": "言語",
  "Apps": "アプリ",
  "Usage": "使い方",
  "Sign out": "ログアウト",
  "Sign in to Vaultemort.": "Vaultemort にログイン",
  "Username": "ユーザー名",
  "Password": "パスワード",
  "Signing in…": "ログイン中…",
  "Open your vault": "ログイン",
  "For security, your session is not saved. Reloading this page signs you out.": "セキュリティのため、セッションは保存されません。ページを再読み込みするとログアウトします。",
  "Checking Vault…": "Vault を確認中…",
  "Private Vault initialization required.": "プライベート接続から Vault を初期化してください。",
  "Vault is sealed. Unseal through the private operator connection.": "Vault はシールされています。管理者用のプライベート接続からシールを解除してください。",
  "Vault is unavailable": "Vault に接続できません",
  "Switch to light mode": "ライトモードに切り替え",
  "Switch to dark mode": "ダークモードに切り替え",
  "Close dialog": "ダイアログを閉じる",
  "Notifications": "通知",
  "Dismiss error": "エラーを閉じる",
  "Dismiss notification": "通知を閉じる",
  "Skip to content": "本文へ移動",
  "Account": "アカウント",
  "Filter apps": "アプリを絞り込み",
  "Find an app…": "アプリを検索…",
  "Create app": "アプリを作成",
  "Create an app": "アプリを作成",
  " to start adding secrets.": "してシークレットを追加しましょう。",
  "No apps yet.": "アプリはまだありません。",
  "No apps match your search.": "検索に一致するアプリがありません。",
  "← All apps": "← アプリ一覧",
  "← Back to apps": "← アプリ一覧に戻る",
  "Version {version}": "バージョン {version}",
  "Loading…": "読み込み中…",
  " · Unsaved changes": " · 未保存の変更",
  "Rename app": "アプリ名を変更",
  "Save secrets": "シークレットを保存",
  "Secrets": "シークレット",
  "Hide values": "値を隠す",
  "Reveal values": "値を表示",
  "Loading secrets…": "シークレットを読み込み中…",
  "Secret {number} name": "シークレット {number} の名前",
  "Secret {number} value": "シークレット {number} の値",
  "Remove secret {number}": "シークレット {number} を削除",
  "secret {number}": "シークレット {number}",
  "No secrets yet.": "シークレットはまだありません。",
  "+ Add secret": "+ シークレットを追加",
  "Tokens": "トークン",
  "Create token": "トークンを作成",
  "Read-only access to this app. Token values are shown only when created.": "このアプリへの読み取り専用アクセスです。トークンの値は作成時のみ表示されます。",
  "Usage history unavailable:": "利用履歴を取得できません：",
  "Activity covers the most recent 32 MiB of the current audit log. Older uses may not appear.": "現在の監査ログの最新 32 MiB が対象です。古い利用履歴は表示されない場合があります。",
  "Loading tokens…": "トークンを読み込み中…",
  "No active tokens.": "有効なトークンはありません。",
  "Active tokens for {name}": "{name} の有効なトークン",
  "Name / accessor": "名前 / アクセサー",
  "Created": "作成日時",
  "Expires / renew by": "有効期限 / 更新期限",
  "Last used": "最終利用",
  "Actions": "操作",
  "No fixed expiry · renewal required": "固定の有効期限なし · 更新が必要",
  "No expiry": "有効期限なし",
  "Unavailable": "取得できません",
  "No recorded use": "利用記録なし",
  "History": "履歴",
  "Revoke": "無効化",
  "Delete app & all history": "アプリとすべての履歴を削除",
  "App name": "アプリ名",
  "Lowercase letters, numbers, hyphens, and underscores.": "半角英小文字、数字、ハイフン、アンダースコアが使用できます。",
  "Creating…": "作成中…",
  "Renaming…": "変更中…",
  "Changes the display name. The Vault path": "表示名のみを変更します。Vault のパス",
  ", existing tokens, and secret history stay the same.": "、既存のトークン、シークレットの履歴は変更されません。",
  "Copy your token now": "トークンをコピーしてください",
  "You can list and revoke this token later, but cannot retrieve its value again.": "このトークンは後で一覧表示や無効化ができますが、値を再表示することはできません。",
  "Done": "完了",
  "Name": "名前",
  "Production server": "本番サーバー",
  "Lifetime": "有効期間",
  "1 hour": "1 時間",
  "24 hours": "24 時間",
  "7 days": "7 日間",
  "30 days": "30 日間",
  "No fixed expiry (renewable)": "固定の有効期限なし（更新可能）",
  "This token can last indefinitely if your app renews it before each 24-hour lease expires using POST /v1/auth/token/renew-self. Vault may grant a shorter lease; use the returned lease duration. Vault Agent can handle renewal.": "POST /v1/auth/token/renew-self で各 24 時間のリースが切れる前に更新すれば、トークンを継続して使用できます。Vault が短いリースを返す場合は、その期間に従ってください。Vault Agent で自動更新できます。",
  "Vault may shorten the requested lifetime. The token remains valid when you sign out.": "Vault が要求より短い有効期間を設定する場合があります。ログアウトしても、このトークンは有効です。",
  "Token usage history": "トークンの利用履歴",
  "Latest 50 recorded requests, newest first. Includes successful requests, renewals, and denied attempts. Activity is a snapshot from when this app was opened.": "記録された最新 50 件を新しい順に表示します。成功したリクエスト、更新、拒否されたアクセスを含みます。履歴はこのアプリを開いた時点のものです。",
  "Only the most recent 32 MiB of the current audit file was scanned.": "現在の監査ファイルの最新 32 MiB のみを確認しました。",
  "No use recorded in the available audit history.": "取得可能な監査履歴に利用記録はありません。",
  "Showing the latest 50 requests. Older entries remain in the audit file.": "最新 50 件を表示しています。古い記録は監査ファイルに残っています。",
  "History starts when auditing was enabled. Rotated files and activity before auditing are not included.": "履歴は監査を有効にした時点から始まります。ローテーション済みのファイルや監査開始前の操作は含まれません。",
  "success": "成功",
  "denied": "拒否",
  "error": "エラー",
  "Made with <3 by": "愛をこめて制作：",
  "© 2026–now Vaultemort™": "© 2026–現在 Vaultemort™",
  "Discard unsaved edits and sign out?": "未保存の変更を破棄してログアウトしますか？",
  "Signed out locally. Vault could not confirm token revocation.": "この画面からログアウトしましたが、Vault でトークンが無効化されたか確認できませんでした。",
  "Discard unsaved edits?": "未保存の変更を破棄しますか？",
  "Created {name}.": "{name} を作成しました。",
  "Save changes to {name}? This replaces its current set of secrets.": "{name} の変更を保存しますか？現在のシークレット一式を置き換えます。",
  "Saved {name}.": "{name} を保存しました。",
  "Permanently delete {name}, including ALL version history?": "{name} とすべてのバージョン履歴を完全に削除しますか？",
  "Deleted {name}.": "{name} を削除しました。",
  "Renamed app to {name}.": "アプリ名を {name} に変更しました。",
  "Token created. Renew within {seconds} seconds to keep it active.": "トークンを作成しました。有効な状態を保つには {seconds} 秒以内に更新してください。",
  "Token created. Expires in {seconds} seconds.": "トークンを作成しました。{seconds} 秒後に期限切れになります。",
  "Token revoked.": "トークンを無効化しました。",
  "Remove {name}? Save changes to apply the removal.": "{name} を削除しますか？変更を保存すると削除が反映されます。",
  "Copied": "コピーしました",
  "Select the code to copy it.": "コードを選択してコピーしてください。",
  "Copy": "コピー",
  "Copy {name}": "{name} をコピー",
  "App": "アプリ",
  "Create an app token in the app’s Tokens section and set its value as": "アプリの「トークン」でトークンを作成し、その値を",
  ". Set your Vaultemort address below, then map your secrets and start the app:": "に設定してください。以下の Vaultemort のアドレスを確認し、シークレットを指定してアプリを起動します：",
};

const LanguageContext = createContext<{
  language: Language;
  setLanguage: (language: Language) => void;
  t: (message: string, values?: Record<string, string | number>) => string;
} | null>(null);

export function LanguageProvider({ children }: { children: ReactNode }) {
  const [language, setLanguage] = useState<Language>(() => {
    const saved = localStorage.getItem("vaultemort-language");
    if (saved === "en" || saved === "ja") return saved;
    if (navigator.language.startsWith("ja")) return "ja";
    return "en";
  });

  useEffect(() => {
    document.documentElement.lang = language;
    localStorage.setItem("vaultemort-language", language);
  }, [language]);

  function t(message: string, values: Record<string, string | number> = {}) {
    let translated = message;
    if (language === "ja") translated = japanese[message] || message;
    return translated.replace(/\{(\w+)\}/g, (match, key: string) => {
      if (values[key] !== undefined) return String(values[key]);
      return match;
    });
  }

  return <LanguageContext.Provider value={{ language, setLanguage, t }}>{children}</LanguageContext.Provider>;
}

export function useTranslation() {
  const context = useContext(LanguageContext);
  if (!context) throw new Error("LanguageProvider is required");
  return context;
}
