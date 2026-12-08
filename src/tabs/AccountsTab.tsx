import type { AppConfig } from "../api";
import { useT } from "../i18n";

/** Replaced by the full accounts tab in Task 7. */
export default function AccountsTab(_props: { config: AppConfig; onConfig: (c: AppConfig) => void }) {
  const t = useT();
  return <div className="tab-body">{t("tabs.accounts")}</div>;
}
