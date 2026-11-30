import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { LocalAiPanel } from "./LocalAiPanel";

const DISMISSED_KEY = "hikaya.localAiOffer.dismissed";

const wasDismissed = () => {
  try {
    return localStorage.getItem(DISMISSED_KEY) === "1";
  } catch {
    return false;
  }
};

/**
 * Offers the AI on this computer at the top of the main window, until it is
 * downloaded, cleanup is set up another way, or the user says not now.
 */
export const LocalAiOffer: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const [show, setShow] = useState(false);

  useEffect(() => {
    if (wasDismissed()) return;
    void commands.hikayaLocalAiStatus().then((status) => {
      // Decided once per launch, so the panel stays while it downloads.
      setShow(Boolean(status?.supported && !status.installed));
    });
  }, []);

  const cleanupOn = getSetting("post_process_enabled");
  const provider = getSetting("post_process_provider_id");
  // Someone who already cleans up with another provider is not nagged.
  if (!show || (cleanupOn && provider !== "hikaya_local")) return null;

  const dismiss = () => {
    try {
      localStorage.setItem(DISMISSED_KEY, "1");
    } catch {
      // Private storage unavailable: it only comes back next launch.
    }
    setShow(false);
  };

  return (
    <div className="w-full max-w-3xl space-y-1">
      <LocalAiPanel />
      <div className="flex justify-end">
        <button
          type="button"
          className="text-sm text-ink-3 hover:text-logo-primary cursor-pointer"
          onClick={dismiss}
        >
          {t("hikaya.localAi.notNow")}
        </button>
      </div>
    </div>
  );
};
