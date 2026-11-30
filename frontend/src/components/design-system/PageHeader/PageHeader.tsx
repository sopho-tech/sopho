import { Flex } from "src/components/design-system/Flex";
import {
  type AccessibilityLevel,
  Heading,
} from "src/components/design-system/Heading/Heading";
import { Text } from "src/components/design-system/Text/Text";

type PageHeaderProps = {
  title: string;
  headingLevel: AccessibilityLevel;
  description?: string;
  actions?: React.ReactNode;
};

export function PageHeader({
  title,
  headingLevel,
  description,
  actions,
}: PageHeaderProps) {
  return (
    <Flex
      direction="row"
      justifyContent="space-between"
      alignItems="flex-start"
      gap="md"
    >
      <Flex direction="column" gap="2xs">
        <Heading accessibilityLevel={headingLevel} size="2xl" textColor="black">
          {title}
        </Heading>
        {description && (
          <Text fontSize="sm" color="darkGrey">
            {description}
          </Text>
        )}
      </Flex>
      {actions}
    </Flex>
  );
}
