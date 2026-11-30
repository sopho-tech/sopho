import { Transition } from "motion/react";

export enum Duration {
  FAST = 0.12,
  SHORT = 0.16,
  MEDIUM = 0.22,
  LONG = 0.4,
}

export const HOVER_INTENT_DELAY_MILLISECONDS = 150;

export const TOOLTIP_OPEN_DELAY_MILLISECONDS = 100;

export const TOOLTIP_SKIP_DELAY_MILLISECONDS = 300;

export const EASE_OUT = [0.2, 0.7, 0.2, 1] as const;

export const indicatorSlideTransition: Transition = {
  type: "spring",
  duration: 0.3,
  bounce: 0,
};

export const instantTransition: Transition = {
  duration: 0,
};

export const rotateToggleTransition: Transition = {
  duration: Duration.MEDIUM,
  ease: EASE_OUT,
};
