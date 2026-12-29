// The toolbar's controls for how the selected text looks.

import { Autocomplete } from "@base-ui/react/autocomplete";
import { Popover } from "@base-ui/react/popover";
import { Toolbar } from "@base-ui/react/toolbar";
import { Baseline, Bold, Italic, Underline } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { Look, TextFormat } from "../format.ts";
import type { TextColor, ThemeColor, ThemeSwatch } from "../types.ts";
import { Button, Gate } from "./Button.tsx";

/** The text that formatting would change. */
export interface SelectedText {
  look?: Look;
  /** Why it cannot be formatted. */
  reason?: string;
}

/** Why a link takes neither an underline nor a colour. */
export const LINKED = "A link is always underlined, in the theme's colour for links";

/** The sizes the engine takes, in points. */
const [SMALLEST, LARGEST] = [1, 4000];

const SIZES = ["10", "12", "14", "16", "18", "20", "24", "28", "32", "36", "40", "44", "48", "54", "60", "72", "96"];

/** The theme's colours as PowerPoint names them. Its two link colours are for links. */
const COLORS: Partial<Record<ThemeColor, string>> = {
  bg1: "Background 1",
  tx1: "Text 1",
  bg2: "Background 2",
  tx2: "Text 2",
  accent1: "Accent 1",
  accent2: "Accent 2",
  accent3: "Accent 3",
  accent4: "Accent 4",
  accent5: "Accent 5",
  accent6: "Accent 6",
};

const TOGGLES = [
  { property: "bold", label: "Bold", Icon: Bold },
  { property: "italic", label: "Italic", Icon: Italic },
  { property: "underline", label: "Underline", Icon: Underline },
] as const;

export function FormatControls(props: {
  text?: SelectedText;
  /** Why nothing can be edited. */
  reason?: string;
  theme: ThemeSwatch[];
  format(change: TextFormat): void;
  notice(message: string): void;
}) {
  const { text, theme, format, notice } = props;
  const look = text?.look ?? {};
  const reason = props.reason ?? text?.reason ?? (text?.look ? undefined : "Select some text, or a shape with text");
  const linked = look.link ? LINKED : undefined;
  return (
    <>
      {TOGGLES.map(({ property, label, Icon }) => (
        <Button
          key={property}
          name={property}
          label={label}
          reason={reason ?? (property === "underline" ? linked : undefined)}
          pressed={text?.look ? (look[property] ?? "mixed") : false}
          onClick={() => format({ [property]: look[property] !== true })}
        >
          <Icon size={16} aria-hidden />
        </Button>
      ))}
      <Size size={look.size} reason={reason} choose={(size) => format({ size })} notice={notice} />
      <Color look={look} theme={theme} reason={reason ?? linked} choose={(color) => format({ color })} />
    </>
  );
}

function Size(props: { size?: number; reason?: string; choose(size: number): void; notice(message: string): void }) {
  const { size, reason, choose, notice } = props;
  const [draft, setDraft] = useState<string | null>(null);
  const highlighted = useRef(false);
  const commit = (value: string) => {
    setDraft(null);
    if (!value.trim()) return;
    const points = Number(value.replace(",", "."));
    if (points >= SMALLEST && points <= LARGEST) choose(points);
    else notice(`A text size is a number from ${SMALLEST} to ${LARGEST}`);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Tab" && draft !== null) {
      event.preventDefault();
      return commit(draft);
    }
    if (event.key !== "Enter") return;
    // Setting a size puts the focus back in the text, where the key would start a paragraph.
    event.preventDefault();
    if (!highlighted.current && draft !== null) commit(draft);
  };
  return (
    <Autocomplete.Root
      items={SIZES}
      mode="none"
      openOnInputClick
      highlightItemOnHover={false}
      onItemHighlighted={(item) => (highlighted.current = item !== undefined)}
      value={draft ?? (size === undefined ? "" : String(size))}
      onValueChange={(value, { reason }) => {
        if (reason === "item-press") commit(value);
        else setDraft(reason === "escape-key" ? null : value);
      }}
    >
      <Gate reason={reason ?? "Size, in points"}>
        <Toolbar.Input
          className="deckify-size"
          data-deckify="size"
          aria-label="Size, in points"
          disabled={!!reason}
          onKeyDown={onKeyDown}
          onBlur={() => setDraft(null)}
          onFocus={(event) => event.currentTarget.select()}
          render={<Autocomplete.Input />}
        />
      </Gate>
      <Autocomplete.Portal>
        <Autocomplete.Positioner className="deckify-positioner" sideOffset={4}>
          <Autocomplete.Popup className="deckify-menu deckify-sizes">
            <Autocomplete.List>
              {(item: string) => (
                <Autocomplete.Item key={item} value={item} className="deckify-menu-item">
                  {item}
                </Autocomplete.Item>
              )}
            </Autocomplete.List>
          </Autocomplete.Popup>
        </Autocomplete.Positioner>
      </Autocomplete.Portal>
    </Autocomplete.Root>
  );
}

function Color(props: { look: Look; theme: ThemeSwatch[]; reason?: string; choose(color: TextColor): void }) {
  const { look, theme, reason } = props;
  const [open, setOpen] = useState(false);
  if (open && reason) setOpen(false);
  const chose = useRef(false);
  const rgb = theme.find((swatch) => swatch.theme === look.theme_color)?.rgb ?? look.color;
  const choose = (color: TextColor) => {
    chose.current = true;
    setOpen(false);
    props.choose(color);
  };
  return (
    <Popover.Root
      open={open}
      onOpenChange={(open) => {
        chose.current = false;
        setOpen(open);
      }}
    >
      <Gate reason={reason ?? "Colour"}>
        <Toolbar.Button
          className="deckify-button"
          data-deckify="color"
          aria-label="Colour"
          disabled={!!reason}
          render={<Popover.Trigger />}
        >
          <span className="deckify-color">
            <Baseline size={14} aria-hidden />
            <span className="deckify-color-bar" style={{ background: rgb && `#${rgb}` }} />
          </span>
        </Toolbar.Button>
      </Gate>
      <Popover.Portal>
        <Popover.Positioner className="deckify-positioner" sideOffset={4} align="start">
          {/* A colour that is chosen puts the focus back on the slide. */}
          <Popover.Popup className="deckify-menu deckify-colors" aria-label="Colour" finalFocus={() => !chose.current}>
            <div className="deckify-swatches">
              {theme.map((swatch) => {
                const name = COLORS[swatch.theme];
                return (
                  name && (
                    <button
                      key={swatch.theme}
                      type="button"
                      className="deckify-swatch"
                      data-theme-color={swatch.theme}
                      aria-label={name}
                      aria-pressed={look.theme_color === swatch.theme}
                      title={name}
                      style={{ background: `#${swatch.rgb}` }}
                      onClick={() => choose({ theme: swatch.theme })}
                    />
                  )
                );
              })}
            </div>
            <CustomColor rgb={rgb} choose={(rgb) => choose({ rgb })} />
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}

function CustomColor({ rgb, choose }: { rgb?: string; choose(rgb: string): void }) {
  const input = useRef<HTMLInputElement>(null);
  // React's onChange follows each movement in the browser's picker. The
  // native event comes once, with the colour settled on.
  useEffect(() => {
    const element = input.current!;
    const changed = () => choose(element.value.slice(1).toUpperCase());
    element.addEventListener("change", changed);
    return () => element.removeEventListener("change", changed);
  });
  return (
    <label className="deckify-custom-color">
      Another colour
      <input ref={input} type="color" defaultValue={`#${rgb ?? "000000"}`} />
    </label>
  );
}
