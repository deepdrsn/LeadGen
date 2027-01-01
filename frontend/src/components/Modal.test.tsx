import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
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
});
