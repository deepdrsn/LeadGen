import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import Modal from "./Modal";
import UiModal from "./ui/Modal";

function TypingModal({ ModalComponent }: { ModalComponent: typeof Modal }) {
  const [value, setValue] = useState("");
  const [open, setOpen] = useState(true);

  return (
    <ModalComponent open={open} title="Edit profile" onClose={() => setOpen(false)}>
      <input aria-label="Name" value={value} onChange={(event) => setValue(event.target.value)} />
    </ModalComponent>
  );
}

describe("Modal input focus", () => {
  it.each([
    ["shared modal", Modal],
    ["UI modal", UiModal],
  ])("keeps the input focused while typing in the %s", async (_label, ModalComponent) => {
    const user = userEvent.setup();
    render(<TypingModal ModalComponent={ModalComponent} />);

    const nameInput = screen.getByRole("textbox", { name: "Name" });
    await user.type(nameInput, "Pratik");

    expect(nameInput).toHaveValue("Pratik");
    expect(nameInput).toHaveFocus();
  });

  it("portals the dialog outside page stacking contexts and exposes its close control", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    const { container } = render(
      <div className="app-main">
        <div className="app-content">
          <Modal open title="Review resume" onClose={onClose}>
            Resume details
          </Modal>
        </div>
      </div>,
    );

    expect(container.querySelector('[role="dialog"]')).toBeNull();
    await user.click(screen.getByRole("button", { name: "Close dialog" }));
    expect(onClose).toHaveBeenCalledOnce();
  });
});
