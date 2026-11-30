import * as Tooltip from "@radix-ui/react-tooltip";
import {
  TOOLTIP_OPEN_DELAY_MILLISECONDS,
  TOOLTIP_SKIP_DELAY_MILLISECONDS,
} from "src/components/design-system/animation";

type TooltipProviderProps = {
  children: React.ReactNode;
};

export function TooltipProvider({ children }: TooltipProviderProps) {
  return (
    <Tooltip.Provider
      delayDuration={TOOLTIP_OPEN_DELAY_MILLISECONDS}
      skipDelayDuration={TOOLTIP_SKIP_DELAY_MILLISECONDS}
    >
      {children}
    </Tooltip.Provider>
  );
}
