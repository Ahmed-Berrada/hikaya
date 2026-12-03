import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { commands, type LocalAiStatus } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { notify } from "@/stores/noticeStore";
import { Button } from "../ui/Button";
import { SettingsGroup } from "../ui/SettingsGroup";

/** Sent by the backend while the engine and model download. */
const PROGRESS_EVENT = "hikaya-local-ai-progress";
const PROVIDER_ID = "hikaya_local";

type Progress = { done: number; total: number };

const gigabytes = (bytes: number, locale: string) =>
  (bytes / 1e9).toLocaleString(locale, { maximumFractionDigits: 1 });

/**
 * The AI that cleans up dictation on this computer (ADR 0006): one download,
 * then cleanup works with no other app and nothing sent anywhere.
 */
export const LocalAiPanel: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { getSetting } = useSettings();
  const [status, setStatus] = useState<LocalAiStatus | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(async () => {
    setStatus(await commands.hikayaLocalAiStatus());
  }, []);

  useEffect(() => {
    void refresh();
    const unlisten = listen<Progress>(PROGRESS_EVENT, (event) =>
      setProgress(event.payload),
    );
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, [refresh]);

  const install = async () => {
    setBusy(true);
    setProgress({ done: 0, total: status?.download_bytes ?? 0 });
    const result = await commands.hikayaLocalAiInstall();
    if (result.status === "error") {
      notify({
        title: t("hikaya.localAi.errors.install"),
        detail: result.error,
      });
    }
    setProgress(null);
    setBusy(false);
    await refresh();
  };

  const use = async () => {
    setBusy(true);
    const result = await commands.hikayaLocalAiUse();
    if (result.status === "error") {
      notify({ title: t("hikaya.localAi.errors.use"), detail: result.error });
    }
    setBusy(false);
    await refresh();
  };

  if (!status) return null;
  const inUse =
    getSetting("post_process_enabled") &&
    getSetting("post_process_provider_id") === PROVIDER_ID;
  const locale = i18n.language;
  const percent =
    progress && progress.total > 0
      ? Math.min(100, Math.floor((progress.done / progress.total) * 100))
      : 0;

  let body: React.ReactNode;
  if (!status.supported) {
    body = (
      <p className="text-sm text-ink-3">{t("hikaya.localAi.unsupported")}</p>
    );
  } else if (busy && progress) {
    body = (
      <div className="space-y-2" aria-live="polite">
        <div
          className="h-2 w-full rounded bg-line overflow-hidden"
          role="progressbar"
          aria-label={t("hikaya.localAi.downloading")}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
        >
          <div
            className="h-full bg-logo-primary transition-[width]"
            style={{ width: `${percent}%` }}
          />
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <p className="text-sm text-ink-3">
            {t("hikaya.localAi.progress", {
              done: gigabytes(progress.done, locale),
              total: gigabytes(progress.total, locale),
            })}
          </p>
          <Button
            variant="secondary"
            onClick={() => void commands.hikayaLocalAiCancel()}
          >
            {t("hikaya.localAi.cancel")}
          </Button>
        </div>
      </div>
    );
  } else if (!status.installed) {
    body = (
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm text-ink-3">
          {t("hikaya.localAi.notInstalled", {
            size: gigabytes(status.download_bytes, locale),
          })}
        </p>
        <Button onClick={() => void install()} disabled={busy}>
          {t("hikaya.localAi.install")}
        </Button>
      </div>
    );
  } else if (inUse) {
    body = (
      <p className="text-sm">
        {status.running
          ? t("hikaya.localAi.inUseRunning")
          : t("hikaya.localAi.inUse")}
      </p>
    );
  } else {
    body = (
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm text-ink-3">{t("hikaya.localAi.installed")}</p>
        <Button onClick={() => void use()} disabled={busy}>
          {t("hikaya.localAi.use")}
        </Button>
      </div>
    );
  }

  return (
    <SettingsGroup
      title={t("hikaya.localAi.title")}
      description={t("hikaya.localAi.description")}
    >
      <div className="px-4 py-3">{body}</div>
    </SettingsGroup>
  );
};
