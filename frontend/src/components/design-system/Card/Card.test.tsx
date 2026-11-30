import { describe, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react";
import { Card } from "src/components/design-system/Card/Card";

const HOVER_SETTLE_MILLISECONDS = 400;
const CARD_CLASS_NAME = "card-under-test";

function ignoreClick() {}

function waitForHoverToSettle() {
  return new Promise((resolve) =>
    setTimeout(resolve, HOVER_SETTLE_MILLISECONDS),
  );
}

function cardElement(): HTMLElement {
  const renderedCard = document.querySelector<HTMLElement>(
    `.${CARD_CLASS_NAME}`,
  );
  if (!renderedCard) throw new Error("The card was not rendered");
  return renderedCard;
}

async function renderCard(onClick?: () => void) {
  await render(
    <Card className={CARD_CLASS_NAME} onClick={onClick}>
      <Card.Header baseAccessibilityLevel={2}>
        <Card.Title>Weekly revenue</Card.Title>
      </Card.Header>
    </Card>,
  );
}

describe("card", () => {
  test("a card that cannot be clicked has no pointer cursor and no hover state", async () => {
    await renderCard();
    const restingBorderColor = getComputedStyle(cardElement()).borderColor;

    await userEvent.hover(page.getByText("Weekly revenue"));
    await waitForHoverToSettle();

    const hoveredStyle = getComputedStyle(cardElement());
    expect(hoveredStyle.cursor).toBe("auto");
    expect(hoveredStyle.transform).toBe("none");
    expect(hoveredStyle.borderColor).toBe(restingBorderColor);
  });

  test("a clickable card keeps its size and darkens its border when hovered", async () => {
    await renderCard(ignoreClick);
    const restingBorderColor = getComputedStyle(cardElement()).borderColor;

    await userEvent.hover(page.getByText("Weekly revenue"));
    await waitForHoverToSettle();

    const hoveredStyle = getComputedStyle(cardElement());
    expect(hoveredStyle.cursor).toBe("pointer");
    expect(hoveredStyle.transform).toBe("none");
    expect(hoveredStyle.borderColor).not.toBe(restingBorderColor);
  });
});
