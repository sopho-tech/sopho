/// <reference types="@vitest/browser-playwright" />
import { useState } from "react";
import { afterEach, describe, expect, test } from "vitest";
import { cdp, page } from "vitest/browser";
import { render } from "vitest-browser-react";
import { Dialog } from "src/components/Dialog/Dialog";
import { Button, Text } from "src/components/design-system";

function DialogWithTrigger() {
  const [isDialogOpen, setDialogOpen] = useState(false);
  return (
    <>
      <Button
        label="Delete canvas"
        backgroundColor="white"
        shape="rectangle"
        size="md"
        onClick={() => setDialogOpen(true)}
      />
      <Dialog
        shouldOpenDialog={isDialogOpen}
        handleOnOpenChange={setDialogOpen}
        handleDialogClose={() => setDialogOpen(false)}
        title="Delete this canvas?"
        info={<Text>Charts on it are removed.</Text>}
        size="sm"
      />
    </>
  );
}

async function emulateReducedMotion(reducedMotionValue: "reduce" | "") {
  await cdp().send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-reduced-motion", value: reducedMotionValue }],
  });
}

async function openDialog(): Promise<HTMLElement> {
  await render(<DialogWithTrigger />);
  await page.getByRole("button", { name: "Delete canvas" }).click();
  const dialog = page.getByRole("dialog");
  await expect.element(dialog).toBeVisible();
  return dialog.element() as HTMLElement;
}

function definedKeyframeNames(): Set<string> {
  const keyframeNames = new Set<string>();
  for (const styleSheet of Array.from(document.styleSheets)) {
    for (const cssRule of Array.from(styleSheet.cssRules)) {
      if (cssRule instanceof CSSKeyframesRule) {
        keyframeNames.add(cssRule.name);
      }
    }
  }
  return keyframeNames;
}

function expectDefinedAnimation(animatedElement: Element) {
  const animationName = getComputedStyle(animatedElement).animationName;
  expect(animationName).not.toBe("none");
  expect(definedKeyframeNames()).toContain(animationName);
}

describe("dialog", () => {
  afterEach(async () => {
    await emulateReducedMotion("");
  });

  test("the dialog and its backdrop animate in", async () => {
    const dialogElement = await openDialog();
    const backdropElement = dialogElement.previousElementSibling;
    if (!backdropElement) throw new Error("The dialog has no backdrop");

    expectDefinedAnimation(dialogElement);
    expectDefinedAnimation(backdropElement);
  });

  test("the dialog stays centred while it animates", async () => {
    const dialogElement = await openDialog();
    const dialogBounds = dialogElement.getBoundingClientRect();

    expect(
      Math.abs(
        dialogBounds.left + dialogBounds.width / 2 - window.innerWidth / 2,
      ),
    ).toBeLessThan(2);
    expect(
      Math.abs(
        dialogBounds.top + dialogBounds.height / 2 - window.innerHeight / 2,
      ),
    ).toBeLessThan(2);
  });

  test("closing the dialog removes it from the page", async () => {
    await openDialog();

    await page.getByRole("button", { name: "Close" }).click();

    await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
  });

  test("the dialog opens without movement and still closes when reduced motion is requested", async () => {
    await emulateReducedMotion("reduce");
    const dialogElement = await openDialog();

    expect(
      getComputedStyle(dialogElement)
        .getPropertyValue("--motion-scale-from")
        .trim(),
    ).toBe("1");

    await page.getByRole("button", { name: "Close" }).click();

    await expect.element(page.getByRole("dialog")).not.toBeInTheDocument();
  });
});
