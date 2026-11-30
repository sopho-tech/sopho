import { describe, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import { Button } from "src/components/design-system/Button/Button";
import { Box } from "src/components/design-system";

const HOVER_SETTLE_MILLISECONDS = 400;

function waitForHoverToSettle() {
  return new Promise((resolve) =>
    setTimeout(resolve, HOVER_SETTLE_MILLISECONDS),
  );
}

function buttonElement(label: string): HTMLElement {
  return page.getByRole("button", { name: label }).element() as HTMLElement;
}

describe("button", () => {
  test("shows a solid focus ring on every variant when reached by keyboard", async () => {
    await render(
      <Box>
        <Button
          label="Save"
          backgroundColor="accent"
          shape="rectangle"
          size="md"
        />
        <Button
          label="Cancel"
          backgroundColor="white"
          shape="rectangle"
          size="md"
        />
        <Button
          label="Skip"
          backgroundColor="ghost"
          shape="rectangle"
          size="md"
        />
        <Button
          label="Back"
          backgroundColor="transparent"
          shape="rectangle"
          size="md"
        />
      </Box>,
    );

    for (const label of ["Save", "Cancel", "Skip", "Back"]) {
      await userEvent.keyboard("{Tab}");
      const focusedButton = buttonElement(label);
      expect(document.activeElement, label).toBe(focusedButton);
      const focusedStyle = getComputedStyle(focusedButton);
      expect(focusedStyle.outlineStyle, label).toBe("solid");
      expect(focusedStyle.outlineWidth, label).toBe("2px");
      expect(focusedStyle.outlineOffset, label).toBe("2px");
    }
  });

  test("keeps its size when hovered", async () => {
    await render(
      <Button
        label="Save"
        backgroundColor="accent"
        shape="rectangle"
        size="md"
      />,
    );

    await userEvent.hover(page.getByRole("button", { name: "Save" }));
    await waitForHoverToSettle();

    expect(getComputedStyle(buttonElement("Save")).transform).toBe("none");
  });

  test("a disabled button ignores hover and shows the not-allowed cursor", async () => {
    await render(
      <Button
        label="Save"
        backgroundColor="accent"
        shape="rectangle"
        size="md"
        disabled
      />,
    );
    const disabledButton = buttonElement("Save");
    const restingBackground = getComputedStyle(disabledButton).backgroundColor;

    await userEvent.hover(page.getByRole("button", { name: "Save" }), {
      force: true,
    });
    await waitForHoverToSettle();

    const hoveredStyle = getComputedStyle(disabledButton);
    expect(hoveredStyle.backgroundColor).toBe(restingBackground);
    expect(hoveredStyle.transform).toBe("none");
    expect(hoveredStyle.cursor).toBe("not-allowed");
  });

  test.for([
    ["sm", 28],
    ["md", 32],
    ["lg", 40],
  ] as const)(
    "a %s button with a one-line label is %ipx tall",
    async ([size, expectedHeight]) => {
      await render(
        <Button
          label="Save"
          backgroundColor="accent"
          shape="rectangle"
          size={size}
        />,
      );

      expect(buttonElement("Save").getBoundingClientRect().height).toBe(
        expectedHeight,
      );
    },
  );

  test("grows instead of clipping when its label wraps", async () => {
    await render(
      <Box sx={{ width: "72px" }}>
        <Button
          label="Create a new connection"
          backgroundColor="accent"
          shape="rectangle"
          size="md"
          fullWidth
        />
      </Box>,
    );
    const wrappedButton = buttonElement("Create a new connection");

    expect(wrappedButton.getBoundingClientRect().height).toBeGreaterThan(32);
    expect(wrappedButton.scrollHeight).toBeLessThanOrEqual(
      wrappedButton.clientHeight,
    );
  });
});
