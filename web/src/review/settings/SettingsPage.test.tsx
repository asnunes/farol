import { fireEvent, render, screen, waitFor } from "@/testing/queries";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { api, type BooleanSetting, type Config, type LensRow, type TextSetting } from "@/api";
import { SettingsPage } from "./SettingsPage";
import type { SettingsSection } from "@/hooks/useSettingsRoute";

const overview: LensRow = { id: "overview", title: "Overview", group: "pr", prompt: "Say it.", enabled: true };

beforeEach(() => {
  vi.spyOn(api, "config").mockResolvedValue(config("Answer it."));
  vi.spyOn(api, "lenses").mockResolvedValue({ lenses: [overview] });
});
afterEach(() => vi.restoreAllMocks());

it("saves a switch as it is flipped, with no bar to press", async () => {
  const save = vi.spyOn(api, "setSetting").mockResolvedValue(config("Answer it.", false));
  show("general");

  fireEvent.click(await screen.findByRole("switch", { name: "Open browser automatically" }));

  await waitFor(() => expect(save).toHaveBeenCalledWith("open_browser", false));
  await waitFor(() => expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("false"));
  expect(api.config).toHaveBeenCalledTimes(1);
  expect(api.lenses).not.toHaveBeenCalled();
  expect(screen.queryByRole("region", { name: "Unsaved changes" })).toBeNull();
});

it("holds an edited instruction until the bar's Save, and Discard puts it back", async () => {
  const save = vi.spyOn(api, "saveInstructions").mockResolvedValue({ resource: config("Only answer."), errors: {} });
  show("instructions");
  const field = await screen.findByRole("textbox", { name: "Send or Ask" });

  fireEvent.change(field, { target: { value: "Only answer." } });
  expect(screen.getByText("1 unsaved change")).toBeTruthy();
  expect(save, "nothing is written while typing").not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Discard" }));
  expect((field as HTMLTextAreaElement).value).toBe("Answer it.");

  fireEvent.change(field, { target: { value: "Only answer." } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByRole("region", { name: "Unsaved changes" })).toBeNull());
  expect(save).toHaveBeenCalledWith([{ key: "send_instruction", value: "Only answer." }]);
});

it("restores a default as a draft, and sends it as a reset on Save", async () => {
  const reset = vi.spyOn(api, "saveInstructions").mockResolvedValue({ resource: config("The default."), errors: {} });
  show("instructions");

  fireEvent.click(await screen.findByRole("button", { name: "Reset to default" }));
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe("The default.");
  expect(reset).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(reset).toHaveBeenCalledWith([{ key: "send_instruction", value: null }]));
});

it("keeps a draft the server refused, with the reason under it", async () => {
  vi.spyOn(api, "saveInstructions").mockRejectedValue(new Error("Cannot write config"));
  show("instructions");

  fireEvent.change(await screen.findByRole("textbox"), { target: { value: "Only answer." } });
  fireEvent.click(screen.getByRole("button", { name: "Save" }));

  expect((await screen.findByRole("alert")).textContent).toBe("Cannot write config");
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe("Only answer.");
  expect(screen.getByText("1 unsaved change")).toBeTruthy();
});

it("flips a lens at once, but holds its words, a new lens and a deletion for Save", async () => {
  const change = vi.spyOn(api, "saveLens").mockResolvedValue({ lenses: [overview] });
  const batch = vi.spyOn(api, "saveLensDrafts")
    .mockResolvedValueOnce({ resource: { lenses: [overview] }, errors: { "new:1": "Invalid title" } })
    .mockResolvedValue({ resource: { lenses: [overview] }, errors: {} });
  show("lenses");

  fireEvent.click(await screen.findByRole("switch", { name: "Overview is on" }));
  await waitFor(() => expect(change).toHaveBeenCalledWith("overview", { enabled: false }));

  fireEvent.click(screen.getByRole("button", { name: "Edit" }));
  fireEvent.change(screen.getByRole("textbox", { name: "Title" }), { target: { value: "Summary" } });
  fireEvent.click(screen.getAllByRole("button", { name: "Add lens" })[2]);
  fireEvent.change(screen.getAllByRole("textbox", { name: "Title" })[1], { target: { value: "Migrations" } });
  fireEvent.change(screen.getAllByRole("textbox", { name: /Prompt/ })[1], { target: { value: "What each does." } });
  expect(screen.getByText("2 unsaved changes")).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  expect(await screen.findByText("Invalid title")).toBeTruthy();
  expect(batch.mock.calls).toEqual([[[
    { key: "lens:overview", kind: "edit", id: "overview", title: "Summary", prompt: "Say it." },
    { key: "new:1", kind: "add", group: "file", title: "Migrations", prompt: "What each does." },
  ]]]);
  expect(screen.getByText("1 unsaved change")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(screen.queryByText("1 unsaved change")).toBeNull());
  expect(batch.mock.calls[1][0].map(change => change.key)).toEqual(["new:1"]);

  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  expect(batch).toHaveBeenCalledTimes(2);
  fireEvent.click(screen.getByRole("button", { name: "Save" }));
  await waitFor(() => expect(batch).toHaveBeenLastCalledWith([{ key: "lens:overview", kind: "remove", id: "overview" }]));
});

it("asks before leaving with something unsaved", async () => {
  const guard = { current: () => true };
  render(<SettingsPage section="instructions" onSection={vi.fn()} onClose={vi.fn()} guard={guard} />);
  fireEvent.change(await screen.findByRole("textbox"), { target: { value: "Only answer." } });
  const ask = vi.spyOn(window, "confirm").mockReturnValue(false);

  expect(guard.current()).toBe(false);
  expect(ask).toHaveBeenCalled();
});

function show(section: SettingsSection) {
  return render(<SettingsPage section={section} onSection={vi.fn()} onClose={vi.fn()} guard={{ current: () => true }} />);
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
    actions: [{ id: "block.explain", label: "Explain a block", target: {kind:"origin"}, diagnostic: null }],
    providers: [{ id:"work", label:"Work Claude", harness:"Claude Code", available:true,
      catalog:{diagnostic:null,models:[{providerDefault:false,id:"first",label:"First model",efforts:["high","low"]}]} }],
  };
  vi.spyOn(api, "agents").mockResolvedValue(view);
  const save = vi.spyOn(api, "saveAgentActions").mockResolvedValue({ resource: view, errors: {} });
  show("agents");
  fireEvent.click(await screen.findByRole("button", {name:/Configure Explain a block/}));
  const destination = await screen.findByLabelText("Default destination");
  expect(screen.queryByLabelText("Model")).toBeNull();
  fireEvent.change(destination, { target: { value: "work" } });
  fireEvent.change(screen.getByLabelText("Model"), {target:{value:"model:first"}});
  fireEvent.change(screen.getByLabelText("Effort"), {target:{value:"high"}});
  fireEvent.click(screen.getByRole("button", {name:"Save"}));
  await waitFor(() => expect(save).toHaveBeenCalledWith([{ key: "block.explain", target: {
    kind:"independent", provider:"work", options:{model:"first",effort:"high",manual:false},
  } }]));
});
