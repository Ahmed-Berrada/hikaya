import type { Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const defaultSettings: Record<string, unknown> = JSON.parse(
  readFileSync(
    fileURLToPath(new URL("./default-settings.json", import.meta.url)),
    "utf8",
  ),
);

/** What a test wants the fake backend to answer for a command. */
export type CommandHandlers = Record<string, (args: any) => unknown>;

export interface MockProposal {
  pattern: string;
  replacement: string;
  count: number;
}

export interface MockOptions {
  /** Overrides for the app settings. */
  settings?: Record<string, unknown>;
  /** Rule suggestions the fake backend starts with. */
  proposals?: MockProposal[];
  /** Version the fake app reports. */
  appVersion?: string;
  /** Meetings the fake backend starts with. */
  meetings?: Record<string, unknown>[];
  /** Starting state of the fake hub connection. */
  hub?: Record<string, unknown>;
  /** Dictations the fake History starts with. */
  history?: { id: number; text: string }[];
  /** UI language, as the OS would report it. */
  locale?: string;
}

/**
 * Runs the real frontend in a plain browser by standing in for Tauri.
 *
 * Commands answer from `window.__HIKAYA_MOCK__.handlers` (set per test with
 * `page.evaluate`, or through the built-in learning backend below). Unknown
 * commands answer `null` and are listed in `window.__HIKAYA_MOCK__.unknown`.
 */
export const mockTauri = async (page: Page, options: MockOptions = {}) => {
  const settings = { ...defaultSettings, ...options.settings };
  await page.addInitScript(
    ({ settings, locale, proposals, history, hub, appVersion, meetings }) => {
      type Rule = {
        id: number;
        pattern: string;
        replacement: string;
        enabled: boolean;
        source: string;
        created_at: number;
      };
      const state = {
        rules: [] as Rule[],
        prefs: {
          voice_commands: true,
          adapt_to_app: true,
          tell_speakers_apart: false,
          styles: {
            personal: "casual",
            work: "casual",
            email: "formal",
            other: "formal",
          },
          learn_from_edits: true,
          keep_voice_samples: false,
        },
        snippets: [] as { id: string; cue: string; text: string }[],
        localAi: {
          supported: true,
          installed: false,
          installing: false,
          running: false,
          download_bytes: 2_535_371_763,
        },
        /** Set by a test to finish a pending local AI download. */
        finishInstall: null as null | (() => void),
        proposals: [...proposals],
        nextId: 1,
        calls: [] as { cmd: string; args: unknown }[],
        unknown: [] as string[],
        hub: {
          state: "not_connected",
          url: null as string | null,
          device_name: null as string | null,
          message: null as string | null,
          pending: 0,
          refused: 0,
          last_sync_at: null as number | null,
        },
        hubPassphrase: "correct horse battery staple",
        meetings: [...meetings] as any[],
        activeMeeting: null as any,
        saved: [] as { path: string; contents: string }[],
        history: history.map(({ id, text }) => ({
          id,
          file_name: `hikaya-${id}.wav`,
          timestamp: 1763200000 + id,
          saved: false,
          title: "",
          transcription_text: text,
          post_processed_text: null,
          post_process_prompt: null,
          post_process_requested: false,
          source_name: null,
          language: "fr",
          language_source: null,
        })) as Record<string, unknown>[],
      };
      const callbacks = new Map<number, (payload: unknown) => void>();
      let nextCallback = 1;

      const learning: Record<string, (args: any) => unknown> = {
        hikaya_list_rules: () => [...state.rules].reverse(),
        hikaya_list_proposals: () => state.proposals,
        hikaya_add_rule: ({ pattern, replacement }) => {
          const rule = {
            id: state.nextId++,
            pattern: pattern.trim(),
            replacement: replacement.trim(),
            enabled: true,
            source: "manual",
            created_at: 0,
          };
          state.rules.push(rule);
          return rule;
        },
        hikaya_set_rule_enabled: ({ id, enabled }) => {
          const rule = state.rules.find((r) => r.id === id);
          if (rule) rule.enabled = enabled;
          return null;
        },
        hikaya_delete_rule: ({ id }) => {
          state.rules = state.rules.filter((r) => r.id !== id);
          return null;
        },
        hikaya_accept_proposal: ({ pattern, replacement }) => {
          state.proposals = state.proposals.filter(
            (p) => p.pattern !== pattern,
          );
          const rule = {
            id: state.nextId++,
            pattern,
            replacement,
            enabled: true,
            source: "learned",
            created_at: 0,
          };
          state.rules.push(rule);
          return rule;
        },
        hikaya_dismiss_proposal: ({ pattern }) => {
          state.proposals = state.proposals.filter(
            (p) => p.pattern !== pattern,
          );
          return null;
        },
        hikaya_list_snippets: () => state.snippets,
        hikaya_save_snippet: ({ cue, text }) => {
          const snippet = { id: `s${state.nextId++}`, cue, text };
          state.snippets.push(snippet);
          return snippet;
        },
        hikaya_delete_snippet: ({ id }) => {
          state.snippets = state.snippets.filter((s) => s.id !== id);
          return null;
        },
        hikaya_voice_samples: () => ({
          count: 3,
          folder: "/data/hikaya-voice",
        }),
        hikaya_open_voice_folder: () => null,
        hikaya_local_ai_status: () => ({ ...state.localAi }),
        hikaya_local_ai_install: () =>
          new Promise((resolve) => {
            state.localAi.installing = true;
            (state as any).cancelInstall = () => resolve(null);
            state.finishInstall = () => {
              state.localAi = {
                ...state.localAi,
                installing: false,
                installed: true,
              };
              if (!settings.post_process_enabled) {
                settings.post_process_enabled = true;
                settings.post_process_provider_id = "hikaya_local";
              }
              (window as any).__HIKAYA_MOCK__.emit("settings-changed", {
                setting: "post_process_provider_id",
              });
              resolve(null);
            };
          }),
        hikaya_local_ai_cancel: () => {
          // The pending install returns without installing, as in Rust.
          state.localAi.installing = false;
          state.finishInstall = null;
          (state as any).cancelInstall?.();
          return null;
        },
        hikaya_local_ai_use: () => {
          settings.post_process_enabled = true;
          settings.post_process_provider_id = "hikaya_local";
          (window as any).__HIKAYA_MOCK__.emit("settings-changed", {
            setting: "post_process_provider_id",
          });
          return null;
        },
        hikaya_get_prefs: () => state.prefs,
        hikaya_set_prefs: ({ prefs }) => {
          state.prefs = prefs;
          return null;
        },
        hikaya_stats: () => ({
          words_today: 312,
          words_week: 4821,
          words_total: 18250,
          dictations_total: 640,
          minutes_saved: 335,
          rules: state.rules.length,
          learned_rules: state.rules.filter((r) => r.source === "learned")
            .length,
          top_corrections: [],
        }),
        hikaya_meeting_active: () => state.activeMeeting,
        hikaya_meetings_list: () =>
          state.meetings.map((m) => ({
            id: m.id,
            title: m.title,
            started_at: m.started_at,
            duration_ms: m.duration_ms,
            status: m.status,
            system_audio: m.system_audio,
            has_summary: !!m.summary,
            line_count: m.lines.length,
          })),
        hikaya_meeting_get: ({ id }) => {
          const m = state.meetings.find((x) => x.id === id);
          if (!m) return null;
          return {
            meeting: {
              id: m.id,
              title: m.title,
              started_at: m.started_at,
              duration_ms: m.duration_ms,
              status: m.status,
              system_audio: m.system_audio,
              has_summary: !!m.summary,
              line_count: m.lines.length,
            },
            lines: m.lines.map((l: Record<string, unknown>) => ({
              voice: null,
              ...l,
            })),
            summary: m.summary ?? null,
            voices: m.voices ?? [],
          };
        },
        hikaya_meeting_start: ({ title }) => {
          const id = state.meetings.length + 100;
          state.activeMeeting = {
            id,
            title: title.trim() || "2026-11-16 18:00",
            started_at: Date.now() - 65_000,
            microphone: "Laptop microphone",
            system_audio: "Monitor of Speakers",
            system_audio_error: null,
          };
          state.meetings.push({
            id,
            title: state.activeMeeting.title,
            started_at: state.activeMeeting.started_at,
            duration_ms: 0,
            status: "recording",
            system_audio: true,
            lines: [
              {
                start_ms: 0,
                end_ms: 30000,
                speaker: "others",
                text: "Bonjour, on commence ?",
              },
            ],
          });
          return state.activeMeeting;
        },
        hikaya_meeting_stop: () => {
          const m = state.meetings.find(
            (x) => x.id === state.activeMeeting?.id,
          );
          if (m) Object.assign(m, { status: "done", duration_ms: 65_000 });
          const id = state.activeMeeting?.id;
          state.activeMeeting = null;
          return id;
        },
        hikaya_meeting_split_speakers: ({ id }) => {
          const m = state.meetings.find((x) => x.id === id);
          if (!m) throw "no such meeting";
          // As the backend does: "others" lines get voices, numbered by turn.
          let n = 0;
          m.lines = m.lines.map((l: Record<string, unknown>) =>
            l.speaker === "others" ? { ...l, voice: (n++ % 2) + 1 } : l,
          );
          return n > 1 ? 2 : 1;
        },
        hikaya_meeting_rename_voice: ({ id, voice, name }) => {
          const m = state.meetings.find((x) => x.id === id);
          if (!m) throw "no such meeting";
          m.voices = (m.voices ?? []).filter(
            (v: { voice: number }) => v.voice !== voice,
          );
          if (name.trim()) m.voices.push({ voice, name: name.trim() });
          return null;
        },
        hikaya_meeting_summarize: ({ id }) => {
          const m = state.meetings.find((x) => x.id === id);
          m.summary =
            "## TL;DR\nLa démo est décalée à jeudi.\n\n## Action items\n- [ ] You: prévenir Sarah";
          return m.summary;
        },
        hikaya_meeting_rename: ({ id, title }) => {
          state.meetings.find((x) => x.id === id).title = title.trim();
          return null;
        },
        hikaya_meeting_delete: ({ id }) => {
          state.meetings = state.meetings.filter((x) => x.id !== id);
          return null;
        },
        hikaya_meeting_export: ({ id, format, labels }) => {
          const m = state.meetings.find((x) => x.id === id);
          return format === "srt"
            ? "1\n00:00:00,000 --> 00:00:30,000\n"
            : `# ${m.title}\n\n## ${labels.transcript}\n`;
        },
        hikaya_meeting_save_export: ({ path, contents }) => {
          state.saved.push({ path, contents });
          return null;
        },
        "plugin:dialog|save": () => "/home/user/Documents/meeting.md",
        hikaya_hub_status: () => ({ ...state.hub }),
        hikaya_hub_connect: ({ url, deviceName, passphrase }) => {
          if (!/^https?:\/\//.test(url)) {
            throw "the address must start with http:// or https://";
          }
          if (passphrase !== state.hubPassphrase)
            throw "the passphrase is wrong";
          Object.assign(state.hub, {
            state: "up_to_date",
            url: url.replace(/\/+$/, ""),
            device_name: deviceName.trim(),
            pending: 0,
            last_sync_at: 1763300000000,
          });
          return { ...state.hub };
        },
        hikaya_hub_unlock: ({ passphrase }) => {
          if (passphrase !== state.hubPassphrase)
            throw "the passphrase is wrong";
          Object.assign(state.hub, { state: "up_to_date", pending: 0 });
          return { ...state.hub };
        },
        hikaya_hub_sync_now: () => {
          Object.assign(state.hub, { state: "up_to_date", pending: 0 });
          return { ...state.hub };
        },
        hikaya_hub_disconnect: () => {
          Object.assign(state.hub, {
            state: "not_connected",
            url: null,
            device_name: null,
            pending: 0,
            last_sync_at: null,
          });
          return { ...state.hub };
        },
        hikaya_correct_history_entry: ({ id, correctedText }) => {
          const entry = state.history.find((e) => e.id === id);
          if (entry) entry.transcription_text = correctedText;
          return [{ from: "a med", to: "Ahmed" }];
        },
      };

      const listeners: Record<string, number[]> = {};
      const core: Record<string, (args: any) => unknown> = {
        get_app_settings: () => settings,
        get_default_settings: () => settings,
        get_history_entries: () => ({
          entries: state.history,
          has_more: false,
          next_cursor: null,
        }),
        get_available_models: () => [],
        get_retired_models: () => [],
        get_active_notices: () => [],
        get_current_model: () => "",
        check_custom_sounds: () => ({ start: false, stop: false }),
        is_update_checks_locked: () => false,
        get_available_microphones: () => [],
        get_available_output_devices: () => [],
        get_microphone_channels: () => [],
        "plugin:event|listen": ({ event, handler }: any) => {
          (listeners[event] ??= []).push(handler);
          return nextCallback++;
        },
        "plugin:event|unlisten": () => null,
        "plugin:app|version": () => appVersion,
      };

      Object.assign(state.hub, hub);
      (window as any).__HIKAYA_MOCK__ = {
        state,
        handlers: {},
        /** Sends a backend event to the page, as Rust's app.emit does. */
        emit: (event: string, payload: unknown) => {
          for (const id of listeners[event] ?? []) {
            callbacks.get(id)?.({ event, id, payload });
          }
        },
      };
      (window as any).__TAURI_OS_PLUGIN_INTERNALS__ = {
        os_type: "linux",
        platform: "linux",
        family: "unix",
        arch: "x86_64",
        version: "6.0",
        eol: "\n",
        exe_extension: "",
      };
      (window as any).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener: () => {},
      };
      (window as any).__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main", windowLabel: "main" },
        },
        transformCallback: (callback: (payload: unknown) => void) => {
          const id = nextCallback++;
          callbacks.set(id, callback);
          return id;
        },
        unregisterCallback: (id: number) => callbacks.delete(id),
        convertFileSrc: (path: string) => path,
        invoke: async (cmd: string, args: unknown) => {
          state.calls.push({ cmd, args });
          const custom = (window as any).__HIKAYA_MOCK__.handlers[cmd];
          const handler = custom ?? learning[cmd] ?? core[cmd];
          if (handler) return handler(args);
          if (cmd === "plugin:os|locale") return locale;
          if (!state.unknown.includes(cmd)) state.unknown.push(cmd);
          return null;
        },
      };
    },
    {
      settings,
      locale: options.locale ?? "en-US",
      proposals: options.proposals ?? [],
      history: options.history ?? [],
      hub: options.hub ?? {},
      appVersion: options.appVersion ?? "0.4.0",
      meetings: options.meetings ?? [],
    },
  );
};
