import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { OpenAgentSettings, ReviewRecipients } from "@/hooks/useRecipients";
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
              defaultFor: [],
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
    expect(screen.queryByText("farol open")).toBeNull();
    fireEvent.keyDown(
      screen.getByRole("button", { name: "Send: choose destination" }),
      { key: "Enter" },
    );
    const menu = await screen.findByRole("menu");

    expect(within(menu).getByText("farol open")).toBeTruthy();
    expect(
      within(menu)
        .getByRole("menuitem", { name: /Codex/ })
        .getAttribute("aria-disabled"),
    ).toBe("true");
    expect(
      within(menu).queryByText(/Codex|signed in/i, { selector: "span,div" }),
    ).toBeNull();
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Providers" }));
    expect(open).toHaveBeenCalledOnce();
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
      screen.queryByRole("button", { name: "Send to Claude Code" }),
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
    fireEvent.click(
      screen.getByRole("button", { name: "Send to Claude Code" }),
    );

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
    const ask = screen.getByRole("button", { name: "Send to Codex" });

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

    expect(
      screen.getByRole("button", { name: "Send to Codex", busy: false }),
    ).toBe(ask);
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

    const ask = screen.getByRole("button", { name: "Send to Claude Code" });

    expect(ask.querySelector("svg")).toBeTruthy();
    expect(within(ask).getByText("Send")).toBeTruthy();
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
