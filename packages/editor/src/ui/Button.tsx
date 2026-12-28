import { Toolbar } from "@base-ui/react/toolbar";
import { Tooltip } from "@base-ui/react/tooltip";
import type { ReactElement, ReactNode } from "react";

/** Says why a control cannot be used. */
export function Gate({ reason, children }: { reason?: string; children: ReactElement }) {
  return (
    <Tooltip.Root disabled={!reason}>
      <Tooltip.Trigger render={children} />
      <Tooltip.Portal>
        <Tooltip.Positioner className="deckify-positioner" sideOffset={6}>
          <Tooltip.Popup className="deckify-tooltip">{reason}</Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

export function Button(props: {
  name: string;
  label: string;
  reason?: string;
  /** For a button that is on or off, whether it is on. */
  pressed?: boolean | "mixed";
  onClick(): void;
  children: ReactNode;
}) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger
        render={
          <Toolbar.Button
            className="deckify-button"
            data-deckify={props.name}
            aria-label={props.label}
            aria-pressed={props.pressed}
            disabled={!!props.reason}
            onClick={props.onClick}
          >
            {props.children}
          </Toolbar.Button>
        }
      />
      <Tooltip.Portal>
        <Tooltip.Positioner className="deckify-positioner" sideOffset={6}>
          <Tooltip.Popup className="deckify-tooltip">{props.reason ?? props.label}</Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}
