import styles from "src/components/design-system/PulsingText/PulsingText.module.css";

type PulsingTextFontSize = "xs" | "sm" | "base" | "lg";

type PulsingTextProps = {
  text: string;
  fontSize: PulsingTextFontSize;
};

const fontSizeClassNames: Record<PulsingTextFontSize, string> = {
  xs: styles.fontSizeXs,
  sm: styles.fontSizeSm,
  base: styles.fontSizeBase,
  lg: styles.fontSizeLg,
};

export function PulsingText({ text, fontSize }: PulsingTextProps) {
  return (
    <span className={`${styles.pulsingText} ${fontSizeClassNames[fontSize]}`}>
      {text}
    </span>
  );
}
