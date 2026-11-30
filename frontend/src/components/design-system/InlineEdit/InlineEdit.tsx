import { useState } from "react";
import { Input } from "src/components/design-system/Input";
import { IconButton } from "src/components/design-system/IconButton";
import { Flex } from "src/components/design-system/Flex";
import { Text, type TextColor } from "src/components/design-system/Text/Text";
import {
  Heading,
  type AccessibilityLevel,
} from "src/components/design-system/Heading/Heading";
import { IconSize } from "src/components/design-system/datatypes";
import headingStyles from "src/components/design-system/Heading/Heading.module.css";
import styles from "src/components/design-system/InlineEdit/InlineEdit.module.css";
import classNames from "classnames";

type InlineEditProps = {
  value: string;
  onSave: (value: string) => void;
  headingLevel?: AccessibilityLevel;
  placeholder?: string;
  clearButtonSize?: IconSize;
  defaultValue?: string;
  textColor?: TextColor;
  className?: string;
  readOnly?: boolean;
};

export function InlineEdit({
  value,
  onSave,
  headingLevel,
  placeholder,
  clearButtonSize,
  defaultValue,
  textColor,
  className,
  readOnly = false,
}: InlineEditProps) {
  const [isEditing, setIsEditing] = useState(false);
  const [editValue, setEditValue] = useState(value);

  const effectiveValue = (val: string) =>
    (val?.trim() ?? "") !== "" ? val : (defaultValue ?? "");

  const handleAccept = () => {
    onSave(effectiveValue(editValue));
    setIsEditing(false);
  };

  const handleReject = () => {
    setEditValue(value);
    setIsEditing(false);
  };

  const handleClick = () => {
    if (!isEditing && !readOnly) {
      setEditValue(value);
      setIsEditing(true);
    }
  };

  if (isEditing) {
    return (
      <Flex
        direction="row"
        alignItems="center"
        gap="sm"
        className={classNames(styles.container, className)}
      >
        <div className={styles.inputWrapper}>
          <Input
            value={editValue}
            onChange={(e) => setEditValue(e.target.value)}
            placeholder={placeholder}
            clearButtonSize={clearButtonSize}
            onKeyDown={(e) => {
              if (e.key === "Enter") handleAccept();
              if (e.key === "Escape") handleReject();
            }}
            autoFocus
            className={classNames([
              headingLevel !== undefined
                ? headingStyles[`heading${headingLevel}`]
                : undefined,
              styles["inlineEditInput"],
            ])}
          />
        </div>
        <Flex direction="row" gap="xs" className={styles.actions}>
          <IconButton
            type="check"
            backgroundColor="default"
            iconColor="black"
            iconSize="md"
            onClick={handleAccept}
            tooltip={{ text: "Save" }}
            size="sm"
            className={styles.iconButtonBordered}
          />
          <IconButton
            type="close"
            backgroundColor="default"
            iconColor="black"
            iconSize="md"
            onClick={handleReject}
            tooltip={{ text: "Cancel" }}
            size="sm"
            className={styles.iconButtonBordered}
          />
        </Flex>
      </Flex>
    );
  }

  const displayValue = effectiveValue(value);

  return (
    <div
      className={classNames(styles.viewMode, className)}
      onClick={handleClick}
    >
      {headingLevel !== undefined ? (
        <Heading accessibilityLevel={headingLevel}>{displayValue}</Heading>
      ) : (
        <Text color={textColor}>{displayValue}</Text>
      )}
    </div>
  );
}
