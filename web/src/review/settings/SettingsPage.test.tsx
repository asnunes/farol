import { fireEvent, render, screen, waitFor } from "@/testing/queries";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  api,
  type BooleanSetting,
  type Config,
  type LensRow,
  type TextSetting,
} from "@/api";
import { SettingsPage } from "./SettingsPage";
import type { SettingsSection } from "@/hooks/useSettingsRoute";

const overview: LensRow = {
  id: "overview",
  title: "Overview",
  group: "pr",
  prompt: "Say it.",
  enabled: true,
};

beforeEach(() => {
  vi.spyOn(api, "config").mockResolvedValue(config("Answer it."));
  vi.spyOn(api, "authoring").mockResolvedValue({
    lenses: [{ ...overview, highlights: [] }],
    highlights: [],
    problems: [],
  });
});
afterEach(() => vi.restoreAllMocks());

it("saves a switch as it is flipped, with no bar to press", async () => {
  const save = vi
    .spyOn(api, "setSetting")
    .mockResolvedValue(config("Answer it.", false));

  show("general");

  fireEvent.click(
    await screen.findByRole("switch", { name: "Open browser automatically" }),
  );

  await waitFor(() => expect(save).toHaveBeenCalledWith("open_browser", false));
  await waitFor(() =>
    expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe(
      "false",
    ),
  );
  expect(api.config).toHaveBeenCalledTimes(1);
  expect(api.authoring).not.toHaveBeenCalled();
  expect(screen.queryByRole("region", { name: "Unsaved changes" })).toBeNull();
});

it("holds an edited instruction until the bar's Save, and Discard puts it back", async () => {
  const save = vi
    .spyOn(api, "saveInstructions")
    .mockResolvedValue({ resource: config("Only answer."), errors: {} });

  show("instructions");
  const field = await screen.findByRole("textbox", { name: "Send or Ask" });

  fireEvent.change(field, { target: { value: "Only answer." } });
  expect(screen.getByText("1 unsaved change")).toBeTruthy();
  expect(save, "nothing is written while typing").not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Discard" }));
  expect((field as HTMLTextAreaElement).value).toBe("Answer it.");

  fireEvent.change(field, { target: { value: "Only answer." } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(
      screen.queryByRole("region", { name: "Unsaved changes" }),
    ).toBeNull(),
  );
  expect(save).toHaveBeenCalledWith([
    { key: "send_instruction", value: "Only answer." },
  ]);
});

it("restores a default as a draft, and sends it as a reset on Save", async () => {
  const reset = vi
    .spyOn(api, "saveInstructions")
    .mockResolvedValue({ resource: config("The default."), errors: {} });

  show("instructions");

  fireEvent.click(
    await screen.findByRole("button", { name: "Reset to default" }),
  );
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe(
    "The default.",
  );
  expect(reset).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(reset).toHaveBeenCalledWith([
      { key: "send_instruction", value: null },
    ]),
  );
});

it("keeps a draft the server refused, with the reason under it", async () => {
  vi.spyOn(api, "saveInstructions").mockRejectedValue(
    new Error("Cannot write config"),
  );
  show("instructions");

  fireEvent.change(await screen.findByRole("textbox"), {
    target: { value: "Only answer." },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));

  expect((await screen.findByRole("alert")).textContent).toBe(
    "Cannot write config",
  );
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe(
    "Only answer.",
  );
  expect(screen.getByText("1 unsaved change")).toBeTruthy();
});

it("keeps list controls and editor drafts together until Save", async () => {
  const save = vi.spyOn(api, "saveAuthoring").mockResolvedValue({
    resource: {
      lenses: [
        { ...overview, highlights: [], enabled: false, title: "Summary" },
      ],
      highlights: [],
      problems: [],
    },
    errors: {},
    created: {},
    warning: null,
  });

  show("authoring");
  fireEvent.click(
    await screen.findByRole("switch", { name: "Enable Overview" }),
  );
  expect(save).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Edit Overview" }));
  fireEvent.change(screen.getByRole("textbox", { name: "Name" }), {
    target: { value: "Summary" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Back to lenses" }));
  expect(screen.queryByRole("textbox")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Save configuration" }));
  await waitFor(() =>
    expect(save).toHaveBeenCalledWith([
      {
        key: "overview",
        change: {
          kind: "edit-lens",
          id: "overview",
          title: "Summary",
          group: "pr",
          prompt: "Say it.",
          enabled: false,
          highlights: [],
        },
      },
    ]),
  );
  expect(await screen.findByText("Configuration saved.")).toBeTruthy();
});

it("previews unsaved instructions without saving and returns to the editor", async () => {
  const preview = vi
    .spyOn(api, "previewSkill")
    .mockResolvedValue({ markdown: "# Farol\nDraft instructions" });

  const save = vi.spyOn(api, "saveAuthoring");

  show("authoring");
  fireEvent.click(await screen.findByRole("button", { name: "Edit Overview" }));
  fireEvent.change(screen.getByRole("textbox", { name: "Lens prompt" }), {
    target: { value: "Explain this change." },
  });
  fireEvent.click(screen.getByRole("button", { name: "Open" }));
  expect(await screen.findByText("Draft instructions")).toBeTruthy();
  expect(preview.mock.calls[0][0][0].change).toMatchObject({
    prompt: "Explain this change.",
  });
  expect(save).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(
    (
      screen.getByRole("textbox", {
        name: "Lens prompt",
      }) as HTMLTextAreaElement
    ).value,
  ).toBe("Explain this change.");
});

it("asks before leaving with something unsaved", async () => {
  const guard = { current: () => true };

  render(
    <SettingsPage
      section="instructions"
      onSection={vi.fn()}
      onClose={vi.fn()}
      guard={guard}
    />,
  );
  fireEvent.change(await screen.findByRole("textbox"), {
    target: { value: "Only answer." },
  });
  const ask = vi.spyOn(window, "confirm").mockReturnValue(false);

  expect(guard.current()).toBe(false);
  expect(ask).toHaveBeenCalled();
});

function show(section: SettingsSection) {
  return render(
    <SettingsPage
      section={section}
      onSection={vi.fn()}
      onClose={vi.fn()}
      guard={{ current: () => true }}
    />,
  );
}

function config(instruction: string, browser = true): Config {
  const open: BooleanSetting = {
    key: "open_browser",
    title: "Open browser automatically",
    description: null,
    type: "boolean",
    default: true,
    value: browser,
  };

  const send: TextSetting = {
    key: "send_instruction",
    title: "Send or Ask",
    description: null,
    type: "text",
    default: "The default.",
    value: instruction,
  };

  return { settings: [open, send] };
}

it("configures a newly registered action directly with the efforts its model supports", async () => {
  const view: import("@/wire/AgentsView").AgentsView = {
    actions: [
      {
        id: "block.explain",
        label: "Explain a block",
        target: { kind: "origin" },
        diagnostic: null,
      },
    ],
    providers: [
      {
        id: "work",
        label: "Work Claude",
        harness: "Claude Code",
        available: true,
        catalog: {
          diagnostic: null,
          models: [
            {
              providerDefault: false,
              id: "first",
              label: "First model",
              efforts: ["high", "low"],
            },
          ],
        },
      },
    ],
  };

  vi.spyOn(api, "providerLogins").mockResolvedValue({ work: "signed-in" });
  vi.spyOn(api, "agents").mockResolvedValue(view);

  const save = vi
    .spyOn(api, "saveAgentActions")
    .mockResolvedValue({ resource: view, errors: {} });

  show("agents");
  fireEvent.click(
    await screen.findByRole("button", { name: /Configure Explain a block/ }),
  );
  const destination = await screen.findByLabelText("Default destination");

  expect(screen.queryByLabelText("Model")).toBeNull();
  fireEvent.change(destination, { target: { value: "work" } });
  fireEvent.change(screen.getByLabelText("Model"), {
    target: { value: "model:first" },
  });
  fireEvent.change(screen.getByLabelText("Effort"), {
    target: { value: "high" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(save).toHaveBeenCalledWith([
      {
        key: "block.explain",
        target: {
          kind: "independent",
          provider: "work",
          options: { model: "first", effort: "high", manual: false },
        },
      },
    ]),
  );
});

it("rechecks provider login without confusing an installed CLI with a signed-in account", async () => {
  vi.spyOn(api, "agents").mockResolvedValue({
    actions: [],
    providers: [
      {
        id: "work",
        label: "Work",
        harness: "Codex",
        available: true,
        catalog: { models: [], diagnostic: null },
      },
    ],
  });
  vi.spyOn(api, "providerLogins")
    .mockResolvedValueOnce({ work: "signed-out" })
    .mockResolvedValue({ work: "signed-in" });
  show("agents/providers");
  expect(await screen.findByText("Sign in required")).toBeTruthy();
  expect(screen.getByText("codex login")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Check sign-in" }));
  expect(await screen.findByText("Signed in")).toBeTruthy();
  expect(screen.queryByText("codex login")).toBeNull();
});
