import { TooltipProvider } from "@/components/ui/tooltip";
import { agentSections } from "@/lib/agentSections";
import { AgentsSection } from "./AgentsSection";
import { api, type AgentDraft } from "@/api";
import { useSettingsResource } from "@/hooks/useSettingsResource";
import { useQueryClient } from "@tanstack/react-query";
import { queryKeys } from "@/lib/queryKeys";
import { Fragment, useEffect } from "react";
import { Bot, BookOpen, ScanSearch, SlidersHorizontal, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useConfig } from "@/hooks/useConfig";
import { useDrafts } from "@/hooks/useDrafts";
import { useAuthoring } from "@/hooks/useAuthoring";
import { SECTIONS, type SettingsSection } from "@/hooks/useSettingsRoute";
import { GeneralSection } from "./GeneralSection";
import {
  InstructionsSection,
  type InstructionDraft,
} from "./InstructionsSection";
import { AuthoringSection } from "./authoring/AuthoringSection";
import { SaveBar } from "./SaveBar";
import type { BooleanSetting, Setting, TextSetting } from "@/api";

/** Settings, over the whole page: a section per kind of preference, picked
 * from the side, with what is being edited held until the section's Save.
 *
 * Over the review rather than in place of it: the review stays mounted
 * underneath, so closing Settings puts the reader back exactly where they
 * were. It outgrew the dialog it started as once the lens catalog moved in. */
export function SettingsPage({
  section,
  anchor,
  onSection,
  onClose,
  guard,
}: SettingsPageProps) {
  const config = useConfig(section === "general" || section === "instructions");
  const authoring = useAuthoring(section === "authoring");
  const settings = config.config?.settings ?? [];
  const texts = settings.filter(isText);

  const instructions = useDrafts<InstructionDraft>((changes) =>
    config.saveInstructions(
      changes.map((draft) => ({
        key: draft.key,
        value:
          draft.value ===
          texts.find((setting) => setting.key === draft.key)?.default
            ? null
            : draft.value,
      })),
    ),
  );

  const inAgents = section === "agents";
  const agents = useSettingsResource(["agent-settings"], api.agents, inAgents);
  const client = useQueryClient();

  const agentDrafts = useDrafts<AgentDraft>(async (changes) => {
    const errors = await agents.saveBatch(() => api.saveAgents(changes));

    if (changes.some((change) => !(change.key in errors))) {
      void client.invalidateQueries({ queryKey: queryKeys.comments.all });
      void client.invalidateQueries({ queryKey: ["provider-logins"] });
    }

    return errors;
  });

  const unsaved = instructions.count + authoring.count + agentDrafts.count;
  const saving = config.saving || authoring.saving || agents.saving;

  // Read by whoever closes Settings, which is the address as much as the X.
  guard.current = () =>
    unsaved === 0 || window.confirm("You have unsaved changes. Leave anyway?");

  useEffect(() => {
    if (unsaved === 0) return;
    const hold = (e: BeforeUnloadEvent) => e.preventDefault();

    window.addEventListener("beforeunload", hold);

    return () => window.removeEventListener("beforeunload", hold);
  }, [unsaved]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.key === "Escape" &&
        !e.defaultPrevented &&
        !document.querySelector('[data-slot="dialog-content"]')
      )
        onClose();
    };

    window.addEventListener("keydown", onKey);

    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const drafts =
    section === "instructions"
      ? instructions
      : section === "authoring"
        ? authoring
        : section === "agents"
          ? agentDrafts
          : null;

  return (
    <TooltipProvider>
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="settings-title"
        className="settings fixed inset-0 z-50 flex flex-col bg-ground"
      >
        <header className="flex items-start justify-between gap-4 border-b border-rule bg-surface px-4 py-3 md:px-6">
          <div>
            <h1
              id="settings-title"
              className="font-sans text-base font-semibold text-ink"
            >
              Settings
            </h1>
            <p className="font-sans text-xs text-ink-muted">
              For all repositories on this machine, under your user account.
            </p>
          </div>
          <Button
            variant="ghost"
            size="icon-xs"
            className="text-ink-muted hover:text-ink"
            aria-label="Close settings"
            title="Close (Esc)"
            onClick={onClose}
          >
            <X className="size-4" aria-hidden="true" />
          </Button>
        </header>

        <div className="flex min-h-0 flex-1 flex-col md:flex-row">
          {/* A column on the side, and a row of tabs where there is no room. */}
          <nav
            aria-label="Settings sections"
            className="flex shrink-0 flex-wrap gap-1 border-b border-rule bg-surface px-2 py-2 md:w-60 md:flex-col md:flex-nowrap md:border-r md:border-b-0 md:py-4"
          >
            {SECTIONS.map((one) => {
              const { label, icon: Icon } = SECTION_ITEMS[one];
              const selected = one === "agents" ? inAgents : one === section;

              return (
                <Fragment key={one}>
                  <Button
                    variant="ghost"
                    size="sm"
                    aria-current={
                      selected && one !== "agents" ? "page" : undefined
                    }
                    aria-expanded={one === "agents" ? inAgents : undefined}
                    className={cn(
                      "justify-start font-sans text-sm text-ink-muted hover:bg-sunken hover:text-ink",
                      selected && "bg-sunken text-ink",
                    )}
                    onClick={() => onSection(one)}
                  >
                    <Icon className="size-4" aria-hidden="true" />
                    {label}
                  </Button>
                  {one === "agents" && inAgents && (
                    <div
                      role="group"
                      aria-label="Agents submenu"
                      className="order-last flex w-full flex-wrap gap-1 md:flex-nowrap border-t border-rule pt-1 md:order-none md:ml-4 md:w-auto md:flex-col md:border-l md:border-t-0 md:py-1 md:pl-2"
                    >
                      {Object.entries(agentSections).map(([id, title]) => {
                        const active =
                          (anchor || "providers").split(":")[0] === id;

                        return (
                          <Button
                            key={id}
                            variant="ghost"
                            size="sm"
                            aria-current={active ? "location" : undefined}
                            className={cn(
                              "h-auto whitespace-normal text-left justify-start text-ink-muted",
                              active && "bg-highlight-dim text-highlight",
                            )}
                            onClick={() => onSection("agents", id)}
                          >
                            {title}
                          </Button>
                        );
                      })}
                    </div>
                  )}
                </Fragment>
              );
            })}
          </nav>

          <div className="settings-body relative flex min-h-0 flex-1 flex-col">
            <div className="min-h-0 flex-1 overflow-y-auto px-4 py-6 md:px-8">
              <div className="mx-auto flex max-w-3xl flex-col gap-6">
                <h2 className="font-sans text-lg font-semibold text-ink">
                  {SECTION_ITEMS[section].label}
                </h2>
                {inAgents && (
                  <AgentsSection
                    anchor={anchor}
                    navigate={(target) => onSection("agents", target)}
                    view={agents.data}
                    drafts={agentDrafts}
                    error={agents.error}
                    busy={agents.saving}
                    refresh={(id) =>
                      void agents
                        .save(() => api.refreshProvider(id))
                        .then((error) => {
                          if (!error)
                            void client.invalidateQueries({
                              queryKey: queryKeys.comments.all,
                            });
                        })
                    }
                  />
                )}
                {section === "general" && (
                  <GeneralSection
                    switches={settings.filter(isSwitch)}
                    saving={saving}
                    onSet={(key, value) => void config.setSetting(key, value)}
                  />
                )}
                {section === "instructions" && (
                  <InstructionsSection
                    settings={texts}
                    drafts={instructions}
                    saving={saving}
                  />
                )}
                {section === "authoring" && (
                  <AuthoringSection authoring={authoring} />
                )}
                {config.error && section === "general" && (
                  <p role="alert" className="text-sm text-del-ink">
                    {config.error}
                  </p>
                )}
              </div>
            </div>
            {drafts && drafts.count > 0 && (
              <SaveBar
                label={section === "authoring" ? "Save configuration" : "Save"}
                count={drafts.count}
                saving={saving}
                onSave={() => void drafts.save()}
                onDiscard={drafts.discard}
              />
            )}
          </div>
        </div>
      </div>
    </TooltipProvider>
  );
}

const SECTION_ITEMS = {
  general: { label: "General", icon: SlidersHorizontal },
  agents: { label: "Agents", icon: Bot },
  instructions: { label: "Instructions", icon: BookOpen },
  authoring: { label: "Review authoring", icon: ScanSearch },
} as const;

function isText(setting: Setting): setting is TextSetting {
  return setting.type === "text";
}

function isSwitch(setting: Setting): setting is BooleanSetting {
  return setting.type === "boolean";
}

type SettingsPageProps = {
  section: SettingsSection;
  anchor?: string;
  onSection: (section: SettingsSection, anchor?: string) => void;
  onClose: () => void;
  /** Set here, asked by whoever closes Settings: may it go with what is unsaved? */
  guard: React.RefObject<() => boolean>;
};
