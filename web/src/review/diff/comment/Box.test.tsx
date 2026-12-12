import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { OpenAgentSettings, ReviewRecipients } from "@/hooks/useRecipients";
import { bindSession } from "@/lib/session";
import { Box } from "./Box";
import { threadOn } from "./quoted";

const span = { side: "new" as const, from: 9, to: 9 };

describe("the box a comment is written in", () => {
  it("keeps connection help inside the menu even before typing", async () => {
    const open = vi.fn();

    render(
      <OpenAgentSettings.Provider value={open}>
        <ReviewRecipients.Provider
          value={[
            {
              recipient: { kind: "independent", provider: "codex" },
              label: "Codex",
              harness: "Codex",
              model: null,
              effort: null,
              domain: "ask",
            },
          ]}
        >
          <Box
            active={null}
            label={threadOn(span)}
            onSave={vi.fn()}
            onCancel={vi.fn()}
            agent={null}
            onSaveAndSend={vi.fn()}
          />
        </ReviewRecipients.Provider>
      </OpenAgentSettings.Provider>,
    );
    fireEvent.keyDown(screen.getByRole("button", { name: /Choose agent/ }), {
      key: "Enter",
    });
    const menu = await screen.findByRole("menu");

    expect(within(menu).getByText("Connect original session")).toBeTruthy();
    expect(
      within(menu)
        .getByRole("menuitemradio", { name: /Codex/ })
        .getAttribute("aria-checked"),
    ).toBe("true");
    fireEvent.click(
      within(menu).getByRole("menuitem", { name: "Configure Codex" }),
    );
    expect(open).toHaveBeenCalledWith("ask:codex");
  });

  it("offers both connection paths when the review has no agents", async () => {
    bindSession({
      id: "test",
      repo: "cart",
      alias: "shipping",
      key: "cart",
      branch: "feat/shipping",
      base: "main",
      root: "/work/Cart API",
      available: true,
    });
    const open = vi.fn();
    const send = vi.fn();

    const editor = (linked: boolean) => (
      <OpenAgentSettings.Provider value={open}>
        <ReviewRecipients.Provider
          value={
            linked
              ? [
                  {
                    domain: "ask",
                    recipient: { kind: "origin" },
                    harness: "Codex",
                    label: "Original session",
                    model: null,
                    effort: null,
                  },
                ]
              : []
          }
        >
          <Box
            active={null}
            label={threadOn(span)}
            onSave={vi.fn()}
            onCancel={vi.fn()}
            agent={null}
            onSaveAndSend={send}
          />
        </ReviewRecipients.Provider>
      </OpenAgentSettings.Provider>
    );

    const { rerender } = render(editor(false));

    fireEvent.change(screen.getByRole("textbox"), {
      target: { value: "Keep my question" },
    });
    fireEvent.keyDown(screen.getByRole("button", { name: "Connect agent" }), {
      key: "Enter",
    });
    expect(await screen.findByText("Configure providers")).toBeTruthy();
    fireEvent.click(screen.getByText("Connect original session"));
    expect(await screen.findByText("Waiting for connection…")).toBeTruthy();

    const preview = screen.getByRole<HTMLTextAreaElement>("textbox", {
      name: "Connection prompt",
    });

    expect(preview.readOnly).toBe(true);
    expect(preview.value).toContain("farol connect");
    expect(preview.value).toContain("/work/Cart API");
    expect(preview.value).toContain("feat/shipping");
    const writeText = vi.fn().mockResolvedValue(undefined);

    vi.stubGlobal("navigator", { clipboard: { writeText } });
    try {
      expect(writeText).not.toHaveBeenCalled();
      fireEvent.click(screen.getByRole("button", { name: "Copy prompt" }));
      expect(writeText).toHaveBeenCalledWith(preview.value);
      expect(await screen.findByText("Copied")).toBeTruthy();
    } finally {
      vi.unstubAllGlobals();
    }

    rerender(editor(true));
    expect(await screen.findByText("Original")).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole<HTMLTextAreaElement>("textbox").value).toBe(
      "Keep my question",
    );
    expect(send).not.toHaveBeenCalled();
  });

  it("offers only Comment when no agent session is connected", () => {
    render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={vi.fn()}
        onCancel={vi.fn()}
        agent={null}
        onSaveAndSend={vi.fn()}
      />,
    );

    expect(
      screen.queryByRole("button", { name: "Ask Claude Code" }),
    ).toBeNull();
  });

  it("saves and sends in one press when a session can take it", () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    const onSaveAndSend = vi.fn().mockResolvedValue(undefined);

    render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={onSave}
        onCancel={vi.fn()}
        agent="Claude Code"
        onSaveAndSend={onSaveAndSend}
      />,
    );

    fireEvent.change(screen.getByRole("textbox"), {
      target: { value: "Why this order?" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Ask Claude Code" }));

    expect(onSaveAndSend).toHaveBeenCalledWith("Why this order?");
    expect(onSave).not.toHaveBeenCalled();
  });

  it("keeps the draft editable after a save finishes with the editor still open", async () => {
    const props = {
      label: threadOn(span),
      onSave: vi.fn(),
      onCancel: vi.fn(),
      agent: "Codex",
      onSaveAndSend: vi.fn(),
    };

    const { rerender } = render(<Box {...props} active={null} />);
    const field = screen.getByRole<HTMLTextAreaElement>("textbox");
    const ask = screen.getByRole("button", { name: "Ask Codex" });

    fireEvent.change(field, { target: { value: "Why?" } });
    rerender(<Box {...props} active="send" />);
    expect(field.disabled).toBe(true);
    expect(screen.getByRole("button", { name: "Sending…", busy: true })).toBe(
      ask,
    );
    expect(
      screen.getByRole<HTMLButtonElement>("button", {
        name: "Save locally",
        busy: false,
      }).disabled,
    ).toBe(true);
    fireEvent.click(ask);
    expect(props.onSaveAndSend).not.toHaveBeenCalled();

    rerender(<Box {...props} active={null} />);

    expect(screen.getByRole("button", { name: "Ask Codex", busy: false })).toBe(
      ask,
    );
    expect(field.disabled).toBe(false);
    expect(field.value).toBe("Why?");
  });

  it("labels the primary action with the connected agent", () => {
    render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={vi.fn()}
        onCancel={vi.fn()}
        agent="Claude Code"
        onSaveAndSend={vi.fn()}
      />,
    );

    const ask = screen.getByRole("button", { name: "Ask Claude Code" });

    expect(within(ask).getByText("Ask")).toBeTruthy();
    expect(
      within(ask).queryByText(/Claude Code/, { selector: "button,span" }),
    ).toBeNull();
    expect(screen.getByRole("button", { name: "Save locally" })).toBeTruthy();
  });

  it("hands focus back without moving the page", () => {
    const opener = document.createElement("button");

    document.body.appendChild(opener);
    opener.focus();
    const focus = vi.spyOn(opener, "focus");

    const { unmount } = render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={vi.fn()}
        onCancel={vi.fn()}
        agent={null}
        onSaveAndSend={vi.fn()}
      />,
    );

    unmount();

    expect(focus).toHaveBeenCalledWith({ preventScroll: true });
    opener.remove();
  });

  it("sends on the plain save shortcut when a session is connected, like the highlighted button", () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    const onSaveAndSend = vi.fn().mockResolvedValue(undefined);

    render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={onSave}
        onCancel={vi.fn()}
        agent="Codex"
        onSaveAndSend={onSaveAndSend}
      />,
    );
    const box = screen.getByRole("textbox");

    fireEvent.change(box, { target: { value: "Why?" } });

    fireEvent.keyDown(box, { key: "Enter", metaKey: true });

    expect(onSaveAndSend).toHaveBeenCalledWith("Why?");
    expect(onSave).not.toHaveBeenCalled();
  });

  it("only saves with shift held", () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    const onSaveAndSend = vi.fn().mockResolvedValue(undefined);

    render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={onSave}
        onCancel={vi.fn()}
        agent="Codex"
        onSaveAndSend={onSaveAndSend}
      />,
    );
    const box = screen.getByRole("textbox");

    fireEvent.change(box, { target: { value: "Why?" } });

    fireEvent.keyDown(box, { key: "Enter", metaKey: true, shiftKey: true });

    expect(onSave).toHaveBeenCalledWith("Why?");
    expect(onSaveAndSend).not.toHaveBeenCalled();
  });

  it("only saves on the plain shortcut when no session is connected", () => {
    const onSave = vi.fn().mockResolvedValue(undefined);

    render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={onSave}
        onCancel={vi.fn()}
        agent={null}
        onSaveAndSend={vi.fn()}
      />,
    );
    const box = screen.getByRole("textbox");

    fireEvent.change(box, { target: { value: "Why?" } });

    fireEvent.keyDown(box, { key: "Enter", metaKey: true });

    expect(onSave).toHaveBeenCalledWith("Why?");
  });

  it("offers the thread as a pending comment only when asked to, and on the shifted key", () => {
    const onAddAsPending = vi.fn().mockResolvedValue(undefined);

    const { unmount } = render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={vi.fn()}
        onCancel={vi.fn()}
        agent="Codex"
        onSaveAndSend={vi.fn()}
      />,
    );

    expect(
      screen.queryByRole("button", { name: "Add as pending comment" }),
    ).toBeNull();
    unmount();

    render(
      <Box
        active={null}
        label={threadOn(span)}
        onSave={vi.fn()}
        onCancel={vi.fn()}
        agent="Codex"
        onSaveAndSend={vi.fn()}
        onAddAsPending={onAddAsPending}
      />,
    );
    const box = screen.getByRole("textbox");

    fireEvent.change(box, { target: { value: "Rename it." } });
    fireEvent.keyDown(box, { key: "Enter", metaKey: true, shiftKey: true });

    expect(onAddAsPending).toHaveBeenCalledWith("Rename it.");
  });
});
