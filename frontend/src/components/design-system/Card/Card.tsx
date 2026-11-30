import styles from "src/components/design-system/Card/Card.module.css";
import { Flex } from "src/components/design-system/Flex";
import {
  AccessibilityLevel,
  Heading,
} from "src/components/design-system/Heading/Heading";
import { useContext, createContext } from "react";

type CardVariant = "outline" | "ghost" | "filled";

type CardRootProps = {
  children: React.ReactNode;
  className?: string;
  variant?: CardVariant;
  onClick?: () => void;
  sx?: React.CSSProperties;
};

type CardContextType = {
  variant?: CardVariant;
};

const CardContext = createContext<CardContextType | null>(null);

const CardRoot = ({
  children,
  className,
  variant,
  onClick,
  sx,
}: CardRootProps) => {
  const contextValue = {
    variant: variant,
  };
  const cardClassName = [
    styles.card,
    onClick ? styles.interactive : undefined,
    className,
  ]
    .filter(Boolean)
    .join(" ");
  return (
    <CardContext value={contextValue}>
      <Flex
        onClick={onClick}
        sx={sx}
        className={cardClassName}
        backgroundColor="default"
        borderRadius="xl"
        paddingX="xl"
        paddingY="md"
        direction="column"
        gap="lg"
        height="100%"
        justifyContent="space-between"
      >
        {children}
      </Flex>
    </CardContext>
  );
};

CardRoot.displayName = "Card";

type CardHeaderProps = {
  children: React.ReactNode;
  baseAccessibilityLevel: AccessibilityLevel;
};

type CardHeaderContextType = {
  baseAccessibilityLevel: AccessibilityLevel;
};

const CardHeaderContext = createContext<CardHeaderContextType | null>(null);

const useCardHeaderContext = () => {
  const context = useContext(CardHeaderContext);
  if (!context) {
    throw "CardHeader compound components must be used within CardHeader parent component";
  }
  return context;
};

const CardHeader = ({ children, baseAccessibilityLevel }: CardHeaderProps) => {
  const contextValue = {
    baseAccessibilityLevel: baseAccessibilityLevel,
  };
  return (
    <CardHeaderContext value={contextValue}>
      <Flex direction="column" gap="sm">
        {children}
      </Flex>
    </CardHeaderContext>
  );
};

CardHeader.displayName = "Card.Header";

type CardTitleProps = {
  children: string | null;
};

const CardTitle = ({ children }: CardTitleProps) => {
  const { baseAccessibilityLevel } = useCardHeaderContext();
  return (
    <Heading
      accessibilityLevel={baseAccessibilityLevel}
      size="lg"
      weight="medium"
    >
      {children}
    </Heading>
  );
};

CardTitle.displayName = "Card.Title";

type CardDescriptionProps = CardTitleProps;

const CardDescription = ({ children }: CardDescriptionProps) => {
  const { baseAccessibilityLevel } = useCardHeaderContext();
  const accessibilityLevel = (baseAccessibilityLevel + 1) as AccessibilityLevel;
  return (
    <Heading
      accessibilityLevel={accessibilityLevel}
      size="base"
      weight="normal"
      textColor="subtle"
    >
      {children}
    </Heading>
  );
};

CardDescription.displayName = "Card.Description";

type CardContentProps = {
  children: React.ReactNode;
};

const CardContent = ({ children }: CardContentProps) => {
  return (
    <Flex direction="column" gap="sm">
      {children}
    </Flex>
  );
};

CardContent.displayName = "Card.Content";

export const Card = Object.assign(CardRoot, {
  Header: CardHeader,
  Title: CardTitle,
  Description: CardDescription,
  Content: CardContent,
});
