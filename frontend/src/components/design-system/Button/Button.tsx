import { Icon } from "src/components/design-system/Icon";
import React from "react";
import { Text } from "src/components/design-system/Text/Text";
import {
  ButtonSize,
  ButtonType,
  ButtonEmphasis,
  IconType,
} from "src/components/design-system/datatypes";
import styles from "src/components/design-system/Button/Button.module.css";

type ButtonProps = Omit<
  React.ButtonHTMLAttributes<HTMLButtonElement>,
  "children"
> & {
  leadingIconName?: IconType;
  leadingImage?: { src: string; alt: string };
  trailingIconName?: IconType;
  label: string;
  shape: "pill" | "rectangle" | "square" | "circle";
  backgroundColor:
    | "accent"
    | "green"
    | "red"
    | "lightgrey"
    | "grey"
    | "transparent"
    | "ghost"
    | "white";
  fullWidth?: boolean;
  contentAlignment?: "start" | "center";
  size: ButtonSize;
  type?: ButtonType;
  emphasis?: ButtonEmphasis;
  ref?: React.Ref<HTMLButtonElement>;
};

function getTextColor(backgroundColor: string) {
  switch (backgroundColor) {
    case "accent":
      return "white";
    case "grey":
      return "black";
    case "red":
      return "white";
    case "ghost":
      return "subtle";
    default:
      return "default";
  }
}

const buttonSizeToFontSize = {
  sm: "sm",
  md: "sm",
  lg: "base",
} as const;

export const Button = ({
  onClick,
  leadingIconName,
  leadingImage,
  trailingIconName,
  label,
  shape,
  backgroundColor,
  disabled = false,
  fullWidth = false,
  contentAlignment = "start",
  size,
  type = "button",
  emphasis,
  ref,
  ...restProps
}: ButtonProps) => {
  const backgroundColorClassName = styles[backgroundColor];
  const sizeClassName =
    styles[`size${size.charAt(0).toUpperCase() + size.slice(1)}`];
  const fullWidthClassName = fullWidth ? styles.fullWidth : "";
  const contentAlignmentClassName =
    contentAlignment === "center" ? styles.contentCenter : "";
  const textColor = getTextColor(backgroundColor);
  const iconColor =
    backgroundColor === "white" || backgroundColor === "ghost"
      ? "grey"
      : "white";

  return (
    <button
      {...restProps}
      ref={ref}
      type={type}
      disabled={disabled}
      data-shape={shape}
      data-emphasis={emphasis}
      className={`${styles.button} ${sizeClassName} ${backgroundColorClassName} ${fullWidthClassName} ${contentAlignmentClassName}`}
      onClick={onClick}
    >
      {leadingIconName && (
        <Icon type={leadingIconName} color={iconColor}></Icon>
      )}
      {leadingImage && (
        <img
          src={leadingImage.src}
          alt={leadingImage.alt}
          className={styles.leadingImage}
        />
      )}
      <Text color={textColor} fontSize={buttonSizeToFontSize[size]}>
        {label}
      </Text>
      {trailingIconName && (
        <Icon type={trailingIconName} color={iconColor}></Icon>
      )}
    </button>
  );
};
