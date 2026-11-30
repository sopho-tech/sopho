import { describe, expect, test } from "vitest";
import { page } from "vitest/browser";
import { render } from "vitest-browser-react";
import { Button } from "src/components/design-system/Button/Button";
import { PageHeader } from "src/components/design-system/PageHeader/PageHeader";

describe("page header", () => {
  test("shows the title at the given heading level with its description and actions", async () => {
    await render(
      <PageHeader
        headingLevel={2}
        title="Connections"
        description="Manage data sources."
        actions={
          <Button
            label="New"
            backgroundColor="accent"
            shape="rectangle"
            size="md"
          />
        }
      />,
    );

    await expect
      .element(page.getByRole("heading", { level: 2, name: "Connections" }))
      .toBeVisible();
    await expect.element(page.getByText("Manage data sources.")).toBeVisible();
    await expect
      .element(page.getByRole("button", { name: "New" }))
      .toBeVisible();
  });

  test("renders only the title when there is no description or action", async () => {
    await render(<PageHeader headingLevel={2} title="Profile" />);

    await expect
      .element(page.getByRole("heading", { level: 2, name: "Profile" }))
      .toBeVisible();
    expect(page.getByRole("button").elements()).toHaveLength(0);
    expect(document.querySelectorAll("span")).toHaveLength(0);
  });
});
