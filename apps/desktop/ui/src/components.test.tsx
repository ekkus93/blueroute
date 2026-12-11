// @vitest-environment jsdom
import React from "react";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { Button, Card, EmptyState, Loading, Notice, StatusBadge } from "./components";

afterEach(cleanup);

test("a status badge carries text and a decorative icon, never color alone", () => {
  render(<StatusBadge tone="warning">Working, with problems</StatusBadge>);
  const badge = screen.getByText("Working, with problems");
  expect(badge.className).toContain("tone-warning");
  const icon = badge.querySelector("svg");
  expect(icon?.getAttribute("aria-hidden")).toBe("true");
  expect(icon?.querySelector("path")?.getAttribute("d")).toMatch(/^M/);
});

test("errors are alerts, other notices are polite status, and static ones are neither", () => {
  render(
    <>
      <Notice tone="error" title="Something went wrong" />
      <Notice tone="ok">Saved</Notice>
      <Notice tone="info" live={false}>
        Background note
      </Notice>
    </>,
  );
  expect(screen.getByRole("alert").textContent).toContain("Something went wrong");
  expect(screen.getByRole("status").textContent).toContain("Saved");
  expect(screen.getByText("Background note").closest("[role]")).toBeNull();
});

test("buttons are Material buttons that default to type=button and carry their variant", () => {
  render(
    <form>
      <Button variant="danger">Remove</Button>
      <Button type="submit" variant="filled" icon="add">
        Save
      </Button>
      <Button variant="text" disabled>
        Later
      </Button>
    </form>,
  );
  const remove = screen.getByText("Remove");
  expect(remove.tagName).toBe("MD-FILLED-BUTTON");
  expect(remove.getAttribute("type")).toBe("button");
  expect(remove.className).toBe("danger");
  const save = screen.getByText("Save");
  expect(save.getAttribute("type")).toBe("submit");
  expect(save.querySelector('svg[slot="icon"]')).not.toBeNull();
  expect(screen.getByText("Later").tagName).toBe("MD-TEXT-BUTTON");
  expect(screen.getByText("Later").hasAttribute("disabled")).toBe(true);
});

test("cards are labelled regions; empty and loading states are distinct", () => {
  render(
    <Card id="h" heading="Devices">
      <EmptyState title="No devices yet">Join a network first.</EmptyState>
      <Loading />
    </Card>,
  );
  expect(screen.getByRole("region", { name: "Devices" })).toBeTruthy();
  expect(screen.getByText("No devices yet").closest(".empty")).not.toBeNull();
  const loading = screen.getByRole("status");
  expect(loading.tagName).toBe("OUTPUT");
  expect(loading.getAttribute("aria-busy")).toBe("true");
});
