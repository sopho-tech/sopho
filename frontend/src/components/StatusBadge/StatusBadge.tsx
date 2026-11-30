import {
  Badge,
  type BadgeProps,
} from "src/components/design-system/Badge/Badge";
import { StatusType } from "src/components/Connection/dto";

type StatusBadgeProps = {
  status: StatusType;
  text: string;
};

const badgeVariantByStatus: Record<
  StatusType,
  NonNullable<BadgeProps["variant"]>
> = {
  [StatusType.Active]: "green",
  [StatusType.Inactive]: "subtle",
  [StatusType.Failed]: "red",
};

export function StatusBadge({ status, text }: StatusBadgeProps) {
  return <Badge variant={badgeVariantByStatus[status]}>{text}</Badge>;
}
