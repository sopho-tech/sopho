import { describe, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import * as Toolbar from "@radix-ui/react-toolbar";
import { ActionList } from "src/components/design-system/ActionList/ActionList";
import { DropdownMenu } from "src/components/design-system/DropdownMenu/DropdownMenu";
import { SegmentedControl } from "src/components/design-system/SegmentedControl/SegmentedControl";
import notebookToolbarStyles from "src/components/Notebook/NotebookToolbar/NotebookToolbar.module.css";
import { IconButton } from "src/components/design-system/IconButton/IconButton";
import { Select } from "src/components/design-system/Select/Select";

const TRANSPARENT = "rgba(0, 0, 0, 0)";

function ignoreEvent() {}

function styleOf(role: "button" | "combobox", name: string) {
  return getComputedStyle(page.getByRole(role, { name }).element());
}

function AccessLevelSelect({
  disabled,
  variant,
}: {
  disabled: boolean;
  variant: "outline" | "ghost";
}) {
  return (
    <Select value="viewer" onValueChange={ignoreEvent} disabled={disabled}>
      <Select.Trigger aria-label="Access level" variant={variant} />
      <Select.Content>
        <Select.Item value="viewer">Viewer</Select.Item>
      </Select.Content>
    </Select>
  );
}

describe("action list", () => {
  test("a row reached by keyboard shows an inset focus outline that the list cannot clip", async () => {
    await render(
      <ActionList aria-label="Tenants">
        <ActionList.Item title="Default tenant" onClick={ignoreEvent} />
      </ActionList>,
    );

    await userEvent.keyboard("{Tab}");

    const focusedRowStyle = styleOf("button", "Default tenant");
    expect(focusedRowStyle.outlineStyle).toBe("solid");
    expect(focusedRowStyle.outlineWidth).toBe("2px");
    expect(focusedRowStyle.outlineOffset).toBe("-2px");
    expect(focusedRowStyle.boxShadow).toBe("none");
  });
});

describe("select trigger", () => {
  test("a disabled trigger is dimmed and ignores hover", async () => {
    await render(<AccessLevelSelect disabled variant="outline" />);
    const restingStyle = styleOf("combobox", "Access level");
    const restingBackground = restingStyle.backgroundColor;
    const restingBorderColor = restingStyle.borderColor;

    await userEvent.hover(
      page.getByRole("combobox", { name: "Access level" }),
      {
        force: true,
      },
    );

    const hoveredStyle = styleOf("combobox", "Access level");
    expect(hoveredStyle.opacity).toBe("0.4");
    expect(hoveredStyle.cursor).toBe("not-allowed");
    expect(hoveredStyle.backgroundColor).toBe(restingBackground);
    expect(hoveredStyle.borderColor).toBe(restingBorderColor);
  });

  test("a focused trigger shows its border and halo without a second outline", async () => {
    await render(<AccessLevelSelect disabled={false} variant="outline" />);

    await userEvent.keyboard("{Tab}");

    const focusedStyle = styleOf("combobox", "Access level");
    expect(focusedStyle.outlineStyle).toBe("none");
    expect(focusedStyle.boxShadow).not.toBe("none");
  });

  test("a ghost trigger stays borderless when hovered", async () => {
    await render(<AccessLevelSelect disabled={false} variant="ghost" />);

    await userEvent.hover(page.getByRole("combobox", { name: "Access level" }));

    expect(styleOf("combobox", "Access level").borderColor).toBe(TRANSPARENT);
  });
});

describe("icon button", () => {
  function highlightStyleOf(name: string) {
    return getComputedStyle(
      page.getByRole("button", { name }).element(),
      "::before",
    );
  }

  test("the hover highlight of a button without padding extends past the icon on every side", async () => {
    await render(
      <IconButton
        type="close"
        backgroundColor="default"
        iconColor="grey"
        aria-label="Dismiss"
      />,
    );
    const restingHighlight = highlightStyleOf("Dismiss");
    expect(restingHighlight.backgroundColor).toBe(TRANSPARENT);
    for (const highlightEdge of ["top", "right", "bottom", "left"] as const) {
      expect(restingHighlight[highlightEdge], highlightEdge).toBe("-4px");
    }

    await userEvent.hover(page.getByRole("button", { name: "Dismiss" }));

    await expect
      .poll(() => highlightStyleOf("Dismiss").backgroundColor)
      .not.toBe(TRANSPARENT);
    expect(styleOf("button", "Dismiss").backgroundColor).toBe(TRANSPARENT);
  });

  test("the hover highlight of a padded button matches the button", async () => {
    await render(
      <IconButton
        type="close"
        backgroundColor="transparent"
        iconColor="grey"
        size="md"
        aria-label="Dismiss"
      />,
    );
    expect(highlightStyleOf("Dismiss").top).toBe("0px");

    await userEvent.hover(page.getByRole("button", { name: "Dismiss" }));

    await expect
      .poll(() => highlightStyleOf("Dismiss").backgroundColor)
      .not.toBe(TRANSPARENT);
  });

  test("the highlight never intercepts clicks meant for a neighbour", async () => {
    await render(
      <IconButton
        type="close"
        backgroundColor="default"
        iconColor="grey"
        aria-label="Dismiss"
      />,
    );

    expect(highlightStyleOf("Dismiss").pointerEvents).toBe("none");
  });
});

describe("icon button on a filled background", () => {
  test("a disabled grey button ignores hover", async () => {
    await render(
      <IconButton
        type="close"
        backgroundColor="grey"
        iconColor="grey"
        aria-label="Dismiss"
        disabled
      />,
    );
    const restingBackground = styleOf("button", "Dismiss").backgroundColor;

    await userEvent.hover(page.getByRole("button", { name: "Dismiss" }), {
      force: true,
    });
    await new Promise((resolve) => setTimeout(resolve, 300));

    expect(styleOf("button", "Dismiss").backgroundColor).toBe(
      restingBackground,
    );
  });
});

describe("segmented control", () => {
  const viewOptions = [
    { label: "All", value: "all" },
    { label: "Created by me", value: "mine" },
  ];

  test("is as tall as a medium control", async () => {
    await render(
      <SegmentedControl
        options={viewOptions}
        value="all"
        onValueChange={ignoreEvent}
        size="md"
      />,
    );

    expect(
      page.getByRole("tablist").element().getBoundingClientRect().height,
    ).toBe(32);
  });

  test("a disabled segment keeps its colour when hovered", async () => {
    await render(
      <SegmentedControl
        options={viewOptions}
        value="all"
        onValueChange={ignoreEvent}
        size="md"
        disabled
      />,
    );
    const unselectedSegment = page.getByRole("tab", { name: "Created by me" });
    const restingColor = getComputedStyle(unselectedSegment.element()).color;

    await userEvent.hover(unselectedSegment, { force: true });
    await new Promise((resolve) => setTimeout(resolve, 300));

    expect(getComputedStyle(unselectedSegment.element()).color).toBe(
      restingColor,
    );
  });
});

describe("notebook toolbar button", () => {
  test("shows the focus ring when reached by keyboard", async () => {
    await render(
      <Toolbar.Root>
        <Toolbar.Button
          className={notebookToolbarStyles.trigger}
          aria-label="Add cell"
        >
          +
        </Toolbar.Button>
      </Toolbar.Root>,
    );

    await userEvent.keyboard("{Tab}");

    const focusedStyle = styleOf("button", "Add cell");
    expect(focusedStyle.outlineStyle).toBe("solid");
    expect(focusedStyle.outlineWidth).toBe("2px");
  });
});

describe("dropdown menu", () => {
  async function renderOpenMenu(motion: "scale" | "none") {
    await render(
      <DropdownMenu open modal={false}>
        <DropdownMenu.Trigger>
          <button type="button">Commands</button>
        </DropdownMenu.Trigger>
        <DropdownMenu.Content motion={motion}>
          <DropdownMenu.Item onClick={ignoreEvent}>Summarise</DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu>,
    );
    return getComputedStyle(page.getByRole("menu").element()).animationName;
  }

  test("animates in by default", async () => {
    expect(await renderOpenMenu("scale")).not.toBe("none");
  });

  test("appears instantly when its motion is turned off", async () => {
    expect(await renderOpenMenu("none")).toBe("none");
  });
});
